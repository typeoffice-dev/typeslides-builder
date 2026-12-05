//! A package under standard encryption (MS-OFFCRYPTO 2.3.4), which carries no integrity check,
//! is imported with the password without being asked about, and the import keeps the fact that
//! it could not be verified as a finding.

use std::path::Path;

use typecore_package::Unlocking;
use typeslides_doc::{ImportOptions, import_pptx_with_options};

fn corpus_deck() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/refused/tika-protected-passtika.pptx");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn a_standard_encrypted_package_imports_with_its_password_and_leaves_a_finding() {
    let options = ImportOptions {
        unlocking: Unlocking::password("tika"),
        ..ImportOptions::default()
    };
    let imported = import_pptx_with_options(&corpus_deck(), &options)
        .expect("standard encryption opens with its password and no waiver");
    assert!(
        imported
            .findings
            .iter()
            .any(|f| f.starts_with("EncryptedPackage:") && f.contains("cannot be verified")),
        "{:?}",
        imported.findings
    );
}
