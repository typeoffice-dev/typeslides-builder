//! Exports one function so the wasm size counts the code a round trip reaches.

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub fn probe(input: &[u8]) -> Vec<u8> {
    input.to_vec()
}
