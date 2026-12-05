//! Exports one function so the wasm size counts the code a round trip reaches.

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub fn probe(input: &[u8]) -> Vec<u8> {
    match ooxml_runtime::read_fragment::<proto_c::model::TextBody>(input) { Ok(b) => ooxml_runtime::write_fragment(&b, "p:txBody").into_bytes(), Err(e) => e.0.into_bytes() }
}
