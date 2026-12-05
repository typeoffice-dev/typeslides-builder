//! The rasterizer `typecore-svg`'s documents go through: `rsvg-convert`.

use std::error::Error;
use std::fmt;
use std::path::Path;
use std::process::Command;

/// Why a document could not be rasterized.
#[derive(Debug)]
pub struct SvgError(pub String);

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for SvgError {}

/// The version `rsvg-convert` reports (`rsvg-convert version 2.61.3`).
pub fn rasterizer_version() -> Result<String, SvgError> {
    let out = Command::new("rsvg-convert")
        .arg("--version")
        .output()
        .map_err(|e| SvgError(format!("rsvg-convert: {e}")))?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.lines().next().unwrap_or("").trim().to_owned())
}

/// `svg` rasterized to the PNG at `png` by `rsvg-convert` at the document's
/// own size, onto a white page, as `typecore-raster`'s render is laid
/// over white.
pub fn rasterize(svg: &Path, png: &Path) -> Result<(), SvgError> {
    let status = Command::new("rsvg-convert")
        .args(["--format", "png", "--background-color", "white", "--output"])
        .arg(png)
        .arg(svg)
        .status()
        .map_err(|e| SvgError(format!("rsvg-convert: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(SvgError(format!(
            "rsvg-convert failed on {}: {status}",
            svg.display()
        )))
    }
}
