//! The component names `docs/design/components.md` gives in its tables of base components
//! are the names the registry generates, so the document and the generated declarations
//! change together.

use std::path::Path;

use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::Registry;

/// The first-column names, in backticks, of every table between `from` and the next
/// second-level heading.
fn table_names(doc: &str, from: &str) -> Vec<String> {
    let section = doc
        .split(from)
        .nth(1)
        .unwrap_or_else(|| panic!("no {from}"));
    let section = section.split("\n## ").next().unwrap_or_default();
    let mut out = Vec::new();
    for line in section.lines().filter(|l| l.starts_with("| `")) {
        let first = line.split('|').nth(1).unwrap_or_default();
        for (i, part) in first.split('`').enumerate() {
            if i % 2 == 1 && part.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                out.push(part.to_string());
            }
        }
    }
    out
}

#[test]
fn every_base_component_the_design_names_is_a_component_the_registry_has() {
    let doc = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/components.md"),
    )
    .unwrap();
    let names = table_names(&doc, "\n## 기본 컴포넌트\n");
    assert!(names.len() > 40, "{names:?}");
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let missing: Vec<&String> = names
        .iter()
        .filter(|n| registry.meta(n).is_none())
        .collect();
    assert!(
        missing.is_empty(),
        "components.md names components the registry does not have: {missing:?}"
    );
}
