//! Writes the generated files of `packages/library`, `packages/components` and
//! `typeslides-model` from the registry, and the registry's library tables from
//! `packages/library`.
//!
//! The library tables (`src/library/generated.rs`) are compiled into the registry this step
//! runs on, so when they change the step stops after writing them: run it again to write the
//! files made from the new tables.

use std::path::Path;
use std::process::ExitCode;

use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::package;

/// Writes `content` to `path` and says so, unless the file holds it already; `false` when the write
/// fails. A file left alone keeps its time, so a step that changes nothing makes no crate build
/// again.
fn write(path: &Path, content: &str, shown: &str) -> bool {
    if std::fs::read_to_string(path).is_ok_and(|held| held == content) {
        return true;
    }
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(path, content));
    match written {
        Ok(()) => {
            println!("wrote {shown}");
            true
        }
        Err(e) => {
            eprintln!("{shown}: {e}");
            false
        }
    }
}

fn main() -> ExitCode {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let registry = typeslides_registry::Registry::new(&PRESENTATION_COMPONENTS);
    let library = crate_dir.join("../../packages/library");
    let output = match package::generate(&library, &registry.native_designs()) {
        Ok(o) => o,
        Err(findings) => {
            for f in findings {
                eprintln!("{f}");
            }
            return ExitCode::FAILURE;
        }
    };
    for (file, content) in [
        ("catalog/component.schema.json", &output.component_schema),
        ("catalog/design.schema.json", &output.design_schema),
    ] {
        if !write(
            &library.join(file),
            content,
            &format!("packages/library/{file}"),
        ) {
            return ExitCode::FAILURE;
        }
    }
    let tables = crate_dir.join(package::GENERATED);
    if std::fs::read_to_string(&tables).ok().as_deref() != Some(output.generated_rs.as_str()) {
        if !write(
            &tables,
            &output.generated_rs,
            &format!("crates/typeslides-registry/{}", package::GENERATED),
        ) {
            return ExitCode::FAILURE;
        }
        eprintln!(
            "the library tables changed: run the generate step again to write the files made from them"
        );
        return ExitCode::FAILURE;
    }
    for (file, content) in typeslides_registry::generated_library(&registry) {
        if !write(
            &library.join(&file),
            &content,
            &format!("packages/library/{file}"),
        ) {
            return ExitCode::FAILURE;
        }
    }
    let dir = crate_dir.join("../../packages/components");
    for (file, content) in typeslides_registry::generated(&registry) {
        if !write(
            &dir.join(&file),
            &content,
            &format!("packages/components/{file}"),
        ) {
            return ExitCode::FAILURE;
        }
    }
    let model = crate_dir.join("../typeslides-model");
    for (file, content) in typeslides_registry::generated_model(&registry) {
        if !write(
            &model.join(&file),
            &content,
            &format!("crates/typeslides-model/{file}"),
        ) {
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
