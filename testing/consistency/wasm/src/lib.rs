//! The consistency hashes from a wasm32-unknown-unknown build, the browser's target.
//!
//! The app font set comes from the host: `run-wasm.mjs` supplies `env.typeslides_read_font`,
//! which reads a file of the set from `$TYPECORE_FONTS` on demand, so the wasm build draws
//! text in the same files the native build reads.

use std::io;
use std::sync::{Arc, OnceLock};

use typecore_font::{AppFontSource, AppFonts};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(module = "env")]
extern "C" {
    /// The bytes of `file` of the app font set, or nothing when the host has none.
    fn typeslides_read_font(file: &str) -> Option<Vec<u8>>;
    /// Whether the host has an app font set to read from.
    fn typeslides_has_fonts() -> bool;
}

/// The app font set's files as the host reads them.
struct HostSource;

impl AppFontSource for HostSource {
    fn read(&self, file: &str) -> io::Result<Arc<Vec<u8>>> {
        typeslides_read_font(file).map(Arc::new).ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, format!("the host has no {file}"))
        })
    }
}

/// The app font set over the host's files, once: `None` when the host has none (no text is
/// drawn, as in a native run without `$TYPECORE_FONTS`), the reason when the host has a set
/// that reads no face.
fn fonts() -> Result<Option<&'static Arc<AppFonts>>, JsError> {
    static FONTS: OnceLock<Result<Option<Arc<AppFonts>>, String>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            if !typeslides_has_fonts() {
                return Ok(None);
            }
            AppFonts::checked(HostSource)
                .map(|set| Some(Arc::new(set)))
                .map_err(|e| format!("$TYPECORE_FONTS: {e}"))
        })
        .as_ref()
        .map(Option::as_ref)
        .map_err(|e| JsError::new(e))
}

/// Builds the app font set now, so a host whose set reads no face fails before any deck is
/// hashed, with the first file that did not read.
#[wasm_bindgen]
pub fn check_fonts() -> Result<(), JsError> {
    fonts().map(|_| ())
}

/// `{"stage": "hash", ...}` for one deck.
#[wasm_bindgen]
pub fn hashes_json(deck: &[u8]) -> Result<String, JsError> {
    Ok(typeslides_consistency::hashes_json(deck, fonts()?))
}

/// `{"stage": "hash", ...}` for a deck folder given as `{"path": "text", ...}`.
#[wasm_bindgen]
pub fn source_hashes_json(sources_json: &str) -> Result<String, JsError> {
    Ok(typeslides_consistency::source_hashes_json(
        sources_json,
        fonts()?,
    ))
}

/// The hidden files `typeslides_doc::read_folder` keeps, as a JSON list of deck paths, so the
/// host hands a deck folder over as the native run reads it.
#[wasm_bindgen]
pub fn kept_hidden_files_json() -> String {
    typeslides_consistency::kept_hidden_files_json()
}
