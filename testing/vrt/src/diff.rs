//! Two renders of one slide compared pixel by pixel.
//!
//! A pixel differs when any channel differs by more than nothing, as
//! `testing/reference` counts it; a second count keeps only the pixels where
//! a channel differs by more than [`STRONG`] levels, which an anti-aliased
//! edge drawn a fraction of a pixel apart does not reach.

use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use png::{ColorType, Decoder, Transformations};

/// The channel difference past which a pixel counts as strongly differing.
pub const STRONG: u8 = 64;

/// Why a render could not be read.
#[derive(Debug)]
pub struct DiffError(pub String);

impl fmt::Display for DiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for DiffError {}

/// An 8-bit RGBA image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// How two renders differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Difference {
    /// Pixels where any channel differs; every pixel of the larger render
    /// when the sizes differ.
    pub pixels: u64,
    /// Pixels where a channel differs by more than [`STRONG`].
    pub strong: u64,
    /// The largest channel difference.
    pub max_delta: u8,
    /// The pixels of the render.
    pub total: u64,
}

/// The PNG at `path` as 8-bit RGBA.
pub fn read_png(path: &Path) -> Result<Rgba, DiffError> {
    let file = File::open(path).map_err(|e| DiffError(format!("{}: {e}", path.display())))?;
    let mut decoder = Decoder::new(BufReader::new(file));
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| DiffError(format!("{}: {e}", path.display())))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| DiffError(format!("{}: no buffer size", path.display())))?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| DiffError(format!("{}: {e}", path.display())))?;
    buf.truncate(info.buffer_size());
    let pixels = match info.color_type {
        ColorType::Rgba => buf,
        ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        ColorType::Indexed => {
            return Err(DiffError(format!("{}: an indexed PNG", path.display())));
        }
    };
    Ok(Rgba {
        width: info.width,
        height: info.height,
        pixels,
    })
}

/// Compares two images pixel by pixel.
pub fn difference(a: &Rgba, b: &Rgba) -> Difference {
    if (a.width, a.height) != (b.width, b.height) {
        let larger = u64::from(a.width.max(b.width)) * u64::from(a.height.max(b.height));
        return Difference {
            pixels: larger,
            strong: larger,
            max_delta: u8::MAX,
            total: larger,
        };
    }
    let mut out = Difference {
        pixels: 0,
        strong: 0,
        max_delta: 0,
        total: u64::from(a.width) * u64::from(a.height),
    };
    for (pa, pb) in a
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.pixels.as_chunks::<4>().0)
    {
        let delta = pa
            .iter()
            .zip(pb)
            .map(|(x, y)| x.abs_diff(*y))
            .max()
            .unwrap_or(0);
        if delta > 0 {
            out.pixels += 1;
            out.max_delta = out.max_delta.max(delta);
        }
        if delta > STRONG {
            out.strong += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(pixels: &[[u8; 4]]) -> Rgba {
        Rgba {
            width: u32::try_from(pixels.len()).expect("small"),
            height: 1,
            pixels: pixels.concat(),
        }
    }

    #[test]
    fn a_pixel_differs_by_any_channel_and_strongly_past_the_threshold() {
        let a = image(&[[0, 0, 0, 255], [10, 10, 10, 255], [0, 0, 0, 255]]);
        let b = image(&[[0, 0, 0, 255], [10, 12, 10, 255], [200, 0, 0, 255]]);
        assert_eq!(
            difference(&a, &b),
            Difference {
                pixels: 2,
                strong: 1,
                max_delta: 200,
                total: 3
            }
        );
    }

    #[test]
    fn renders_of_different_sizes_differ_everywhere() {
        let a = image(&[[0, 0, 0, 255]]);
        let b = image(&[[0, 0, 0, 255], [0, 0, 0, 255]]);
        assert_eq!(difference(&a, &b).pixels, 2);
    }
}
