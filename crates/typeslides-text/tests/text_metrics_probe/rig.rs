//! The product's font chain over a probe's faces, for the probes that lay a reading out again.

use std::path::PathBuf;
use std::sync::Arc;

use typecore_font::{AppFonts, DirectorySource, FontReport, FontResolver, SetFont, deck_resolver};

/// The product's font chain over a probe's faces and the app font set.
pub(crate) struct Rig {
    pub(crate) resolver: Box<dyn FontResolver + Send + Sync>,
}

/// The chain over `found`, the bytes of the probe's faces.
pub(crate) fn rig(found: Vec<Vec<u8>>) -> Result<Rig, String> {
    let dir = typecore_font::env::FONTS.get().map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    );
    let app = AppFonts::checked(DirectorySource::new(dir))
        .map_err(|e| format!("the app font set: {e}"))?;
    let faces: Vec<SetFont> = found
        .into_iter()
        .map(|bytes| SetFont {
            bytes: Arc::new(bytes),
            family: None,
        })
        .collect();
    let report = Arc::new(FontReport::default());
    let resolver = deck_resolver(&faces, &Arc::new(app), &report)
        .map_err(|e| format!("the probe's faces: {e}"))?;
    Ok(Rig {
        resolver: Box::new(resolver),
    })
}
