//! The committed answer schemas are the ones the types give.

use std::fs;
use std::path::Path;

#[test]
fn the_committed_schemas_are_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components");
    for (file, content) in typeslides_lang::response_schemas()
        .into_iter()
        .chain(typecore_lsp::response_schemas())
        .chain(typeslides_lang::deck_file_schemas())
    {
        let committed = fs::read_to_string(dir.join(&file)).unwrap_or_default();
        assert!(
            committed == content,
            "packages/components/{file} is stale: run `cargo run -p typeslides-lsp --example generate`"
        );
    }
}
