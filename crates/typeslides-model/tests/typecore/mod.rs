//! Where the TypeCORE checkout this workspace builds with stands, for the tests that read its
//! files: the shared crates' sources, the schemas, the shared fixtures and the PowerPoint
//! readings.

// Each test binary that includes this module uses part of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// `$TYPECORE_DIR`, else the checkout `cargo metadata` resolves for this crate's workspace:
/// TypeCORE's checkout at the pinned commit, or the checkout a local patch names. Read once.
pub fn root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        if let Some(dir) = std::env::var_os("TYPECORE_DIR") {
            return PathBuf::from(dir);
        }
        let model = model_manifest();
        // <root>/crates/typecore-model/Cargo.toml
        model
            .ancestors()
            .nth(3)
            .expect("a manifest three folders below the checkout")
            .to_path_buf()
    })
}

/// The folder of TypeCORE's crate `name`; TypeCORE keeps each crate in `crates/<name>`.
pub fn crate_dir(name: &str) -> PathBuf {
    let dir = root().join("crates").join(name);
    assert!(
        dir.join("Cargo.toml").is_file(),
        "TypeCORE has no crate {name} at {}",
        dir.display()
    );
    dir
}

/// A file or folder under TypeCORE's `testing/`: the schemas, the shared fixtures and the
/// PowerPoint readings.
pub fn testing(path: &str) -> PathBuf {
    root().join("testing").join(path)
}

/// The bytes of a file under TypeCORE's `testing/`.
pub fn read(path: &str) -> Vec<u8> {
    let file = testing(path);
    std::fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// A face of TypeCORE's `testing/fixtures/fonts`.
pub fn fixture_face(name: &str) -> Vec<u8> {
    read(&format!("fixtures/fonts/{name}"))
}

/// typecore-model's manifest among the packages `cargo metadata` lists: the `manifest_path`
/// value that names it.
fn model_manifest() -> PathBuf {
    let out = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--offline",
            "--manifest-path",
        ])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        out.status.success(),
        "cargo metadata: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).expect("cargo metadata prints UTF-8");
    const KEY: &str = "\"manifest_path\":\"";
    text.match_indices(KEY)
        .map(|(at, _)| {
            let value = &text[at + KEY.len()..];
            let end = value.find('"').expect("a closed string");
            // JSON escapes a backslash (a Windows path) as two.
            PathBuf::from(value[..end].replace("\\\\", "\\"))
        })
        .find(|manifest| {
            manifest
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|dir| dir == "typecore-model")
        })
        .expect("the workspace resolves typecore-model")
}
