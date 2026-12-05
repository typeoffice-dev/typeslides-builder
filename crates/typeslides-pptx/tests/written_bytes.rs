//! A written package is the same bytes on every build: its parts are deflated by
//! miniz_oxide (flate2's pure-Rust backend) with a fixed timestamp, so a deck written twice,
//! on another machine or after a dependency moves, hashes the same.

use sha2::{Digest, Sha256};
use typeslides_pptx::{Content, Package, Part, write};

#[test]
fn a_written_package_keeps_its_bytes() {
    let slide = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:sld>{}</p:sld>",
        "<p:sp><p:txBody><a:p><a:r><a:t>Quarterly results</a:t></a:r></a:p></p:txBody></p:sp>"
            .repeat(40)
    );
    let package = Package {
        parts: vec![
            Part {
                name: "ppt/slides/slide1.xml".into(),
                content: Content::Xml(slide.into_bytes()),
            },
            Part {
                name: "ppt/media/image1.bin".into(),
                content: Content::Binary((0..=255u8).cycle().take(4096).collect()),
            },
        ],
        strict: false,
        findings: Vec::new(),
    };
    let bytes = write(&package).expect("the package is written");
    let hex: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    // The bytes zip 2.4.2 wrote through flate2 on miniz_oxide.
    assert_eq!(
        (bytes.len(), hex.as_str()),
        (
            715,
            "4b3b8cd554e5feb48f150dfafe4fb65f15378d2c57e04ea58f0faf3686b53d4a"
        )
    );
}
