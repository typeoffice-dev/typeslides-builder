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
    // Cargo runs the script in the crate's folder. The files are copied beside the generated code
    // and named relative to it, so neither holds where the repository lies.
    let packages = Path::new("../../packages");
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    let copies = out.join("catalog_files");
    if copies.exists() {
        std::fs::remove_dir_all(&copies)?;
    }
    let mut entries: Vec<String> = Vec::new();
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
            let copy = copies.join(&relative);
            if let Some(folder) = copy.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::copy(&path, &copy)?;
            entries.push(relative);
        }
    }
    entries.sort();
    let mut code = String::from("pub(crate) static CATALOG_FILES: &[(&str, &[u8])] = &[\n");
    for relative in entries {
        let copy = format!("catalog_files/{relative}");
        writeln!(code, "    ({relative:?}, include_bytes!({copy:?})),")?;
    }
    code.push_str("];\n");
    std::fs::write(out.join("catalog_files.rs"), code)?;
    Ok(())
}
