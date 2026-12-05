//! The new side drawn by `typecore-raster`, onto white.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use typecore_draw::DisplayList;
use typecore_font::FontFace;
use typecore_raster::Raster;

use crate::diff::Rgba;

/// `list` drawn at its own size by `typecore-raster` and laid over a
/// white page, as the baseline's rasterizer lays it.
pub fn on_white(list: &DisplayList, faces: &[Arc<FontFace>]) -> Result<Rgba, Box<dyn Error>> {
    Ok(over_white(&typecore_raster::render(list, faces, 1.0)?))
}

/// `raster` laid over a white page.
pub fn over_white(raster: &Raster) -> Rgba {
    // White under a premultiplied pixel: the colour plus white times what
    // the pixel leaves uncovered.
    let pixels = raster
        .premultiplied()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let under = 255 - u16::from(p[3]);
            let over = |c: u8| u8::try_from(u16::from(c) + under).unwrap_or(u8::MAX);
            [over(p[0]), over(p[1]), over(p[2]), 255]
        })
        .collect();
    Rgba {
        width: raster.width(),
        height: raster.height(),
        pixels,
    }
}

/// `image` written as an RGBA PNG at `path`.
pub fn write_png(image: &Rgba, path: &Path) -> Result<(), Box<dyn Error>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&image.pixels)?;
    writer.finish()?;
    fs::write(path, out)?;
    Ok(())
}
