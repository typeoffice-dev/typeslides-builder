//! The difference between two renders of one slide, and whether it is within the
//! tolerance measured for that slide.
//!
//! A pixel differs when any of its colour channels differs by more than nothing: both
//! renders come from the same `PowerPoint` and the same rasteriser, so there is no
//! anti-aliasing drift to forgive by default. Where `PowerPoint` itself draws a slide
//! differently on two runs, the figure for those two runs is the slide's tolerance
//! ([`Verdict`]), recorded per slide rather than assumed.

use std::fs::File;
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};

/// Why two renders could not be compared.
#[derive(Debug, thiserror::Error)]
pub enum DiffError {
    /// A render could not be opened.
    #[error("{path}: {source}")]
    Io {
        /// The render.
        path: PathBuf,
        /// What the file system said.
        source: io::Error,
    },
    /// A render is not a PNG the decoder reads.
    #[error("{path}: {message}")]
    Png {
        /// The render.
        path: PathBuf,
        /// What the decoder said.
        message: String,
    },
    /// A render uses a colour layout other than 8-bit RGB or RGBA.
    #[error("{0}: not an 8-bit RGB or RGBA PNG")]
    Layout(PathBuf),
}

/// An 8-bit RGB image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgb {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height` pixels of three bytes each, row by row.
    pub pixels: Vec<u8>,
}

/// How two renders of one slide differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Difference {
    /// Pixels where any channel differs. A size mismatch counts every pixel of the larger
    /// render.
    pub pixels: u64,
    /// The largest difference in any channel of any pixel, 0 to 255.
    pub max_delta: u8,
    /// Whether the two renders have different sizes.
    pub size_mismatch: bool,
}

impl Difference {
    /// No difference at all.
    pub const NONE: Self = Self {
        pixels: 0,
        max_delta: 0,
        size_mismatch: false,
    };
}

/// Compares two images pixel by pixel.
pub fn difference(a: &Rgb, b: &Rgb) -> Difference {
    if (a.width, a.height) != (b.width, b.height) {
        let larger = u64::from(a.width.max(b.width)) * u64::from(a.height.max(b.height));
        return Difference {
            pixels: larger,
            max_delta: u8::MAX,
            size_mismatch: true,
        };
    }
    let mut pixels = 0u64;
    let mut max_delta = 0u8;
    for (pa, pb) in a
        .pixels
        .as_chunks::<3>()
        .0
        .iter()
        .zip(b.pixels.as_chunks::<3>().0)
    {
        let delta = pa
            .iter()
            .zip(pb)
            .map(|(x, y)| x.abs_diff(*y))
            .max()
            .unwrap_or(0);
        if delta > 0 {
            pixels += 1;
            max_delta = max_delta.max(delta);
        }
    }
    Difference {
        pixels,
        max_delta,
        size_mismatch: false,
    }
}

/// The difference between `copy` and whichever of the original's two renders `first` and
/// `second` it is nearer to: fewer differing pixels, then the smaller channel delta. `PowerPoint`
/// draws a slide differently from one export to the next in places (the far end of a blurred,
/// skewed shadow), so a copy drawn like either render of the original is drawn like the
/// original.
pub fn nearest(copy: &Rgb, first: &Rgb, second: &Rgb) -> Difference {
    let (a, b) = (difference(first, copy), difference(second, copy));
    if (b.size_mismatch, b.pixels, b.max_delta) < (a.size_mismatch, a.pixels, a.max_delta) {
        b
    } else {
        a
    }
}

/// Whether a slide's difference is within its tolerance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The difference is no larger than what the same deck rendered twice shows.
    Within,
    /// The difference exceeds it.
    Exceeds,
}

/// Judges `found` against `tolerance`, the difference between two renders of the same
/// deck: within when it differs in no more pixels and by no larger a channel delta, and
/// never when the sizes differ.
pub fn verdict(found: Difference, tolerance: Difference) -> Verdict {
    if found.size_mismatch
        || found.pixels > tolerance.pixels
        || found.max_delta > tolerance.max_delta
    {
        Verdict::Exceeds
    } else {
        Verdict::Within
    }
}

/// Reads a PNG as 8-bit RGB, dropping an alpha channel.
pub fn read_png(path: &Path) -> Result<Rgb, DiffError> {
    let io = |source| DiffError::Io {
        path: path.to_path_buf(),
        source,
    };
    let png = |e: png::DecodingError| DiffError::Png {
        path: path.to_path_buf(),
        message: e.to_string(),
    };
    let decoder = png::Decoder::new(BufReader::new(File::open(path).map_err(io)?));
    let mut reader = decoder.read_info().map_err(png)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| DiffError::Layout(path.to_path_buf()))?;
    let mut buffer = vec![0; size];
    let info = reader.next_frame(&mut buffer).map_err(png)?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err(DiffError::Layout(path.to_path_buf()));
    }
    let bytes = &buffer[..info.buffer_size()];
    let pixels = match info.color_type {
        png::ColorType::Rgb => bytes.to_vec(),
        png::ColorType::Rgba => bytes
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        _ => return Err(DiffError::Layout(path.to_path_buf())),
    };
    Ok(Rgb {
        width: info.width,
        height: info.height,
        pixels,
    })
}
