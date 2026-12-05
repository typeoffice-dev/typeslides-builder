//! What the evaluation's tests share.

use std::path::PathBuf;
use std::sync::Arc;

use typecore_font::{AppFonts, DirectorySource};

/// The app font folder: `$TYPECORE_FONTS`, or `target/fonts` where
/// TypeCORE's `scripts/fetch-fonts.py` puts it.
pub fn fonts_dir() -> PathBuf {
    typecore_font::env::FONTS.get().map_or_else(
        || typeslides_eval::root().join("../../target/fonts"),
        PathBuf::from,
    )
}

/// The app font set in [`fonts_dir`]. A set that reads no face stops the test here with the
/// first file that did not read.
pub fn app_fonts() -> Arc<AppFonts> {
    Arc::new(
        AppFonts::checked(DirectorySource::new(fonts_dir()))
            .unwrap_or_else(|e| panic!("run TypeCORE's scripts/fetch-fonts.py: {e}")),
    )
}
