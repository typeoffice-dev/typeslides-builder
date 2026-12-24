//! The deck's own components in its evaluation (`docs/design/component-model.md`, library
//! components and document components): the host modules that hand their designs to the JSX
//! runtime join the deck's modules, and every module whose elements name a component imports
//! that component's host module. The import is what reruns a module when a design it calls
//! changes, and it adds no line before the module's own: the positions its elements record are
//! the source's.

use std::collections::BTreeSet;
use std::sync::Arc;
use typecore_script::ModuleSources;

use serde_json::Value;
use sha2::{Digest, Sha256};
use typecore_model::assets::DocumentFiles;
use typeslides_registry::Registry;
use typeslides_registry::contract::{DeckComponents, FOLDER, RUNTIME_TABLE};
use typeslides_registry::kits::{KITS, KitEntry, kit_entry};
use typeslides_registry::pins::CONFIG;

use crate::config::deck_config;

/// The kit and the path within its copy of a file under `kits/<kit>/`.
fn in_kit(path: &str) -> Option<KitEntry<'_>> {
    let rest = path.strip_prefix(KITS)?.strip_prefix('/')?;
    kit_entry(rest.split_once('/')?.1)
}

/// Whether `path` is a record of a deck component, a file the evaluation reads through the
/// host modules: `components/<component>/component.json` or `designs/<design>.json`, or of a
/// kit copy: its `kit.json`, which the build checks, or a design record of it.
pub fn is_component_record(path: &str) -> bool {
    match in_kit(path) {
        Some(KitEntry::Record | KitEntry::Design { module: false, .. }) => return true,
        Some(_) => return false,
        None => {}
    }
    let Some(rest) = path.strip_prefix(FOLDER).and_then(|r| r.strip_prefix('/')) else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        [_, "component.json"] => true,
        [_, "designs", file] => file.ends_with(".json"),
        _ => false,
    }
}

/// Whether `path` is a deck component's text (`components/<component>/strings/<locale>.ftl`)
/// or a kit copy's (`kits/<kit>/strings/<locale>.ftl`), which the app shows and no build
/// reads.
pub fn is_component_strings(path: &str) -> bool {
    if let Some(entry) = in_kit(path) {
        return matches!(entry, KitEntry::Strings(_));
    }
    let Some(rest) = path.strip_prefix(FOLDER).and_then(|r| r.strip_prefix('/')) else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    matches!(parts.as_slice(), [_, "strings", file] if file.ends_with(".ftl"))
}

/// The SHA-256 of the path and identity of every component record of `files`, and of the
/// versions the deck config pins (its `library` and `kits`): what a build that reads the records
/// is kept by. A file's identity is what the files hold, so no record is read for it.
pub fn records_hash(files: &dyn DocumentFiles) -> [u8; 32] {
    let mut hash = Sha256::new();
    // The two folders' ranges, in path order: `components/` sorts before `kits/`.
    let (components, kits) = (format!("{FOLDER}/"), format!("{KITS}/"));
    let records = files
        .paths_under(&components)
        .chain(files.paths_under(&kits))
        .filter(|p| is_component_record(p));
    for path in records {
        hash.update(path.as_bytes());
        if let Ok(id) = files.id(path) {
            hash.update(id.0);
        }
    }
    if let Some(Value::Object(config)) = config_json(files) {
        for key in VERSION_KEYS {
            hash.update(key.as_bytes());
            hash.update(config.get(*key).map(Value::to_string).unwrap_or_default());
        }
    }
    hash.finalize().into()
}

/// The members of the deck config that pin versions, which the build reads as records.
const VERSION_KEYS: &[&str] = &["library", "kits"];

fn config_json(files: &dyn DocumentFiles) -> Option<Value> {
    let bytes = files.read(CONFIG).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// The members of the deck config the review alone reads, over the build it is given.
const REVIEW_KEYS: &[&str] = &["policy", "review"];

/// The deck config of `files` as a build reads it beyond the records, as text: without the
/// versions it pins, and without what the review alone reads. A config that does not read is its
/// text as it stands, which the build reports, and a deck without one reads as an empty config.
pub fn config_of_the_build(files: &dyn DocumentFiles) -> String {
    let Ok(bytes) = files.read(CONFIG) else {
        return "{}".into();
    };
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(mut config)) => {
            for key in VERSION_KEYS {
                config.remove(*key);
            }
            if deck_config(files).is_ok() {
                for key in REVIEW_KEYS {
                    config.remove(*key);
                }
            }
            Value::Object(config).to_string()
        }
        _ => String::from_utf8_lossy(&bytes).into_owned(),
    }
}

/// `modules` with the deck's component host modules added and, in every module whose JSX
/// names a component (`tags`, by module path), the imports of their host modules appended.
/// The entry imports the table of components first, on its first line, in every deck: the
/// table runs again when the set of components changes, so the JSX runtime forgets a
/// component the deck no longer has, even the last one.
pub fn link<'t>(
    files: &dyn DocumentFiles,
    entry: &str,
    modules: &mut ModuleSources,
    tags: &dyn Fn(&str) -> Option<&'t BTreeSet<String>>,
) {
    let deck = DeckComponents::of_files(Registry::shared(), files);
    if let Some(js) = modules.get_mut(entry) {
        *js = Arc::from(format!("import \"{}{RUNTIME_TABLE}\";{js}", up(entry)));
    }
    for (path, js) in modules.iter_mut() {
        let Some(names) = tags(path) else {
            continue;
        };
        let imports = deck.runtime_imports(names.iter().map(String::as_str));
        if imports.is_empty() {
            continue;
        }
        let from = up(path);
        let mut linked = js.to_string();
        for import in imports {
            linked.push_str(&format!("\nimport \"{from}{import}\";"));
        }
        linked.push('\n');
        *js = Arc::from(linked);
    }
    modules.extend(
        deck.runtime_modules(Registry::shared())
            .into_iter()
            .map(|(path, js)| (path, Arc::from(js))),
    );
}

/// The specifier prefix from the module at `path` to the deck folder.
fn up(path: &str) -> String {
    match path.matches('/').count() {
        0 => "./".to_string(),
        n => "../".repeat(n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_strings_are_told_apart() {
        assert!(is_component_record("components/Card/component.json"));
        assert!(is_component_record("components/Card/designs/basic.json"));
        assert!(!is_component_record("components/Card/designs/basic.tsx"));
        assert!(!is_component_record("components/index.ts"));
        assert!(is_component_strings("components/Card/strings/ko.ftl"));
        assert!(!is_component_strings("components/Card/component.json"));
        assert!(is_component_record("kits/harbor/kit.json"));
        assert!(is_component_record(
            "kits/harbor/patterns/Cover/designs/plain.json"
        ));
        assert!(!is_component_record(
            "kits/harbor/patterns/Cover/designs/plain.tsx"
        ));
        assert!(!is_component_record("kits/harbor/master.tsx"));
        assert!(is_component_strings("kits/harbor/strings/en.ftl"));
        assert!(!is_component_strings("kits/harbor/kit.json"));
    }
}
