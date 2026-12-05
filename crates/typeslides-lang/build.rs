//! Embeds the files of `@typeslides/components/catalog` (the authoring guide, the cards, the
//! schemas and the examples) and of `@typeslides/library/catalog` (the contracts' catalogs and
//! schemas), so `catalog_file` answers by a path a card or a pattern names without the
//! packages on disk. Only with the `catalog-files` feature.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            files(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A WebAssembly editor leaves the feature off and carries none of these bytes.
    if std::env::var_os("CARGO_FEATURE_CATALOG_FILES").is_none() {
        return Ok(());
    }
    let packages = Path::new(&std::env::var("CARGO_MANIFEST_DIR")?).join("../../packages");
    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    // The catalogs of both packages answer by `catalog/...`: their file names do not meet.
    for name in ["components", "library"] {
        let package = packages.join(name);
        let catalog = package.join("catalog");
        println!("cargo:rerun-if-changed={}", catalog.display());
        let mut found = Vec::new();
        files(&catalog, &mut found)?;
        for path in found {
            let relative = path
                .strip_prefix(&package)?
                .to_string_lossy()
                .replace('\\', "/");
            entries.push((relative, path.canonicalize()?));
        }
    }
    entries.sort();
    let mut code = String::from("pub(crate) static CATALOG_FILES: &[(&str, &[u8])] = &[\n");
    for (relative, path) in entries {
        writeln!(
            code,
            "    ({relative:?}, include_bytes!({:?})),",
            path.display().to_string()
        )?;
    }
    code.push_str("];\n");
    std::fs::write(
        Path::new(&std::env::var("OUT_DIR")?).join("catalog_files.rs"),
        code,
    )?;
    Ok(())
}
