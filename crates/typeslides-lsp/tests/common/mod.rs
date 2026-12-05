//! What the language server tests share: the app font set and an Embedded OpenType wrapper.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use typecore_font::{AppFonts, DirectorySource};

#[path = "../../../typeslides-model/tests/typecore/mod.rs"]
pub mod typecore;

/// The app font set: `$TYPECORE_FONTS`, or `target/fonts` where TypeCORE's `scripts/fetch-fonts.py`
/// puts it. A set that reads no face stops the test here with the reason: measuring text
/// through it takes minutes and shows nothing.
pub fn app_fonts() -> Arc<AppFonts> {
    let dir = typecore_font::env::FONTS.get().map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    );
    let fonts = AppFonts::new(DirectorySource::new(dir)).expect("the app font set's lock reads");
    assert!(
        fonts.reads_a_face(),
        "the app font set reads no face; run TypeCORE's scripts/fetch-fonts.py: {}",
        fonts.failures().first().cloned().unwrap_or_default()
    );
    Arc::new(fonts)
}

/// `payload` in an Embedded OpenType container, as PowerPoint writes a font part.
pub fn eot(payload: &[u8]) -> Vec<u8> {
    let header = 36_usize;
    let mut out = Vec::new();
    out.extend_from_slice(&((header + payload.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x0002_0002_u32.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes());
    out.extend_from_slice(&[0_u8; 18]);
    out.extend_from_slice(&0x504C_u16.to_le_bytes());
    out.extend_from_slice(payload);
    out
}
