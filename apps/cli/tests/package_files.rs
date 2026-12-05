//! `typeslides` on a PPTX it must refuse or warn about. A package protected with a password is a
//! compound file, not a ZIP: every command that reads a package stops with an error that names
//! encryption and writes nothing. A package with a digital signature is read, and `typeslides import`
//! warns that the deck it writes does not carry the signature.

use std::io::{Cursor, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

#[path = "../../../testing/package-files/compound_file.rs"]
mod compound_file;

use compound_file::compound_file;

const ORIGIN: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin";
const SIGNATURE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/signature";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A folder of its own under the target directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // A run's leftovers from an earlier test run, named for this test.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

/// `typeslides <args>` without the app font set.
fn typeslides(args: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_typeslides"))
        .args(args)
        .env_remove("TYPECORE_FONTS")
        .output()
        .expect("typeslides runs")
}

/// The streams of a package encrypted as MS-OFFCRYPTO describes, in a compound file.
fn encrypted() -> Vec<u8> {
    let mut info = vec![4, 0, 4, 0, 0x40, 0, 0, 0];
    info.resize(5000, 7);
    let mut package = 1234u64.to_le_bytes().to_vec();
    package.resize(9000, 9);
    compound_file(
        9,
        &[("EncryptionInfo", info), ("EncryptedPackage", package)],
    )
}

/// `part` with the text `before` replaced by `after`.
fn replaced(part: Vec<u8>, before: &str, after: &str) -> Vec<u8> {
    let text = String::from_utf8(part).expect("a text part");
    assert!(text.contains(before), "{before} is not in the part");
    text.replace(before, after).into_bytes()
}

/// `testing/fixtures/content-parts.pptx` with a digital signature origin, one signature and
/// the content types that name them added.
fn signed() -> Vec<u8> {
    let bytes = std::fs::read(repo().join("testing/fixtures/content-parts.pptx")).expect("deck");
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("a ZIP");
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).expect("an entry");
        let name = file.name().expect("a UTF-8 name").into_owned();
        let mut part = Vec::new();
        file.read_to_end(&mut part).expect("the entry");
        let part = match name.as_str() {
            "_rels/.rels" => replaced(
                part,
                "</Relationships>",
                &format!(
                    "<Relationship Id=\"rIdSig\" Type=\"{ORIGIN}\" \
                     Target=\"_xmlsignatures/origin.sigs\"/></Relationships>"
                ),
            ),
            "[Content_Types].xml" => replaced(
                part,
                "</Types>",
                "<Default Extension=\"sigs\" \
                 ContentType=\"application/vnd.openxmlformats-package.digital-signature-origin\"/>\
                 <Override PartName=\"/_xmlsignatures/sig1.xml\" \
                 ContentType=\"application/vnd.openxmlformats-package.digital-signature-xmlsignature+xml\"/>\
                 </Types>",
            ),
            _ => part,
        };
        out.start_file(name, options).expect("an entry");
        out.write_all(&part).expect("written");
    }
    let signature_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"{SIGNATURE}\" Target=\"sig1.xml\"/></Relationships>"
    );
    let parts: [(&str, &[u8]); 3] = [
        ("_xmlsignatures/origin.sigs", b""),
        (
            "_xmlsignatures/_rels/origin.sigs.rels",
            signature_rels.as_bytes(),
        ),
        (
            "_xmlsignatures/sig1.xml",
            b"<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\" Id=\"idPackageSignature\"/>",
        ),
    ];
    for (name, bytes) in parts {
        out.start_file(name, options).expect("an entry");
        out.write_all(bytes).expect("written");
    }
    out.finish().expect("finished").into_inner()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn an_encrypted_package_is_refused_by_every_command_that_reads_a_package() {
    let dir = scratch("package-files-encrypted");
    let deck = dir.join("protected.pptx");
    std::fs::write(&deck, encrypted()).expect("the file");
    let folder = dir.join("imported");
    let rendered = dir.join("rendered");

    let import = typeslides(&[Path::new("import"), &deck, &folder]);
    assert!(!import.status.success());
    let stderr = text(&import.stderr);
    assert!(
        stderr.starts_with("typeslides import: encrypted: ") && stderr.contains("password"),
        "{stderr}"
    );
    assert!(!folder.exists(), "import wrote a folder");

    let check = typeslides(&[Path::new("check"), &deck]);
    assert!(!check.status.success());
    let stdout = text(&check.stdout);
    assert!(
        stdout.contains("Error: encrypted: ") && stdout.contains("password"),
        "{stdout}"
    );

    let render = typeslides(&[
        Path::new("render"),
        &deck,
        Path::new("--out"),
        &rendered,
        Path::new("--format"),
        Path::new("png"),
    ]);
    assert!(!render.status.success());
    let stderr = text(&render.stderr);
    assert!(
        stderr.contains("encrypted: ") && stderr.contains("password"),
        "{stderr}"
    );
    assert!(!rendered.exists(), "render wrote a folder");
}

#[test]
fn a_signed_package_is_imported_with_a_warning_that_the_signature_is_not_written() {
    let dir = scratch("package-files-signed");
    let deck = dir.join("signed.pptx");
    std::fs::write(&deck, signed()).expect("the file");
    let folder = dir.join("imported");

    let import = typeslides(&[Path::new("import"), &deck, &folder]);
    let stderr = text(&import.stderr);
    assert!(import.status.success(), "{stderr}");
    assert!(
        stderr.contains(
            "typeslides import: warning: the package: its digital signature \
             (_xmlsignatures/origin.sigs, signed by _xmlsignatures/sig1.xml) is not written, since writing the \
             package again invalidates it"
        ),
        "{stderr}"
    );
    assert!(folder.join("deck.tsx").is_file());
}

#[test]
fn an_unsigned_package_is_imported_without_the_signature_warning() {
    let dir = scratch("package-files-unsigned");
    let folder = dir.join("imported");
    let deck = repo().join("testing/fixtures/content-parts.pptx");

    let import = typeslides(&[Path::new("import"), &deck, &folder]);
    let stderr = text(&import.stderr);
    assert!(import.status.success(), "{stderr}");
    assert!(!stderr.contains("digital signature"), "{stderr}");
}
