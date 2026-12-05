//! `--against snapshot`: a case PowerPoint gives no render of, drawn by
//! `typecore-raster` and compared with the render of it committed under
//! `snapshots/`. The pin is the renderer's own earlier output, so it shows
//! that what the renderer draws changed, not that it is right: a change it
//! reports is examined and, when intended, recorded again with `--record`.
//!
//! The pins live under `snapshots/` beside the manifest, one folder per
//! case, `slide-N.png` for each slide the case selects. A slide is drawn in
//! no face of its own, through the product's chain from the app font set
//! (`$TYPECORE_FONTS`) on, and passes when every pixel equals its pin's.

use std::error::Error;
use std::fs;
use std::path::Path;

use typeslides_render::{RenderOptions, render_slide};

use crate::cases::Case;
use crate::diff::{Difference, difference, read_png};
use crate::powerpoint::difference_image;
use crate::powerpoint_fonts::FontIndex;
use crate::raster;

/// One slide compared with its pin.
pub struct Row {
    pub case: String,
    pub slide: u32,
    pub diff: Difference,
    /// Whether this run wrote the pin.
    pub recorded: bool,
}

impl Row {
    /// Every pixel as the pin draws it.
    pub fn passes(&self) -> bool {
        self.diff.pixels == 0
    }
}

/// Every slide `case` selects, drawn and compared with its pin under
/// `pins`, or written there when `record` is set.
pub fn run_case(
    case: &Case,
    fonts: &FontIndex,
    root: &Path,
    pins: &Path,
    out: &Path,
    record: bool,
) -> Result<Vec<Row>, Box<dyn Error>> {
    let bytes = fs::read(root.join(&case.deck))?;
    let deck = typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes)?)?.deck;
    let slides: Vec<u32> = if case.slides.is_empty() {
        (1..=u32::try_from(deck.slides.len())?).collect()
    } else {
        case.slides.clone()
    };
    let faces = fonts.app_faces()?;
    let options = RenderOptions {
        text: Some(fonts.text_fonts(&faces)),
        ..RenderOptions::default()
    };
    let case_out = out.join(&case.name);
    let case_pins = pins.join(&case.name);
    fs::create_dir_all(&case_out)?;
    let mut rows = Vec::new();
    for slide in slides {
        let index = usize::try_from(slide)?.checked_sub(1).ok_or("slide 0")?;
        let rendered = render_slide(&deck, index, &options)?;
        let ours = raster::on_white(&rendered.list, rendered.faces.as_slice())?;
        raster::write_png(&ours, &case_out.join(format!("slide-{slide}.raster.png")))?;
        let pin_path = case_pins.join(format!("slide-{slide}.png"));
        if record {
            fs::create_dir_all(&case_pins)?;
            raster::write_png(&ours, &pin_path)?;
        }
        let pin = read_png(&pin_path).map_err(|e| {
            format!(
                "{}: slide {slide} has no pin ({e}); write it with --record",
                case.name
            )
        })?;
        let diff = difference(&pin, &ours);
        if diff.pixels > 0 && (pin.width, pin.height) == (ours.width, ours.height) {
            raster::write_png(
                &difference_image(&pin, &ours),
                &case_out.join(format!("slide-{slide}.diff.png")),
            )?;
        }
        rows.push(Row {
            case: case.name.clone(),
            slide,
            diff,
            recorded: record,
        });
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_passes_only_with_every_pixel_its_pins() {
        let row = |pixels| Row {
            case: String::from("a"),
            slide: 1,
            diff: Difference {
                pixels,
                strong: 0,
                max_delta: 1,
                total: 100,
            },
            recorded: false,
        };
        assert!(row(0).passes());
        assert!(!row(1).passes());
    }
}
