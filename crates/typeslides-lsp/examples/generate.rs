//! Writes the queries' answer schemas and the deck config's schema into `packages/components`,
//! and the library's catalogs, whose facets come from what each design draws, into
//! `packages/library`.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use typeslides_registry::{PRESENTATION_COMPONENTS, Registry};

/// Writes `content` to `file` in `dir` and says so, unless the file holds it already; `false` when the
/// write fails.
fn write(dir: &Path, shown: &str, file: &str, content: &str) -> bool {
    let path = dir.join(file);
    if fs::read_to_string(&path).is_ok_and(|held| held == content) {
        return true;
    }
    let written = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&path, content));
    match written {
        Ok(()) => {
            println!("wrote {shown}/{file}");
            true
        }
        Err(e) => {
            eprintln!("{file}: {e}");
            false
        }
    }
}

fn main() -> ExitCode {
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let catalogs = match typeslides_lang::library_catalogs(&registry) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let components = packages.join("components");
    for (file, content) in typeslides_lang::response_schemas()
        .into_iter()
        .chain(typecore_lsp::response_schemas())
        .chain(typeslides_lang::deck_file_schemas())
    {
        if !write(&components, "packages/components", &file, &content) {
            return ExitCode::FAILURE;
        }
    }
    let library = packages.join("library");
    for (file, content) in catalogs {
        if !write(&library, "packages/library", &file, &content) {
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
