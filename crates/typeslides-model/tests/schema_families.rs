//! The schema's two families: the DrawingML namespaces every product shares and the
//! PresentationML ones. Every module belongs to one family, each family's tables bind only
//! its own namespaces, and the model's tables are the shared family's followed by the
//! presentation's.

use crate::typecore;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use typecore_model::schema::drawing;
use typeslides_model::schema::{self, presentation};

/// The prefix a schema module models: its name, except `p_roam`.
fn prefix_of(module: &str) -> &str {
    if module == "p_roam" { "pRoam" } else { module }
}

/// The namespace modules of this crate's `src/schema` and typecore-model's, by file or folder
/// name.
fn modules() -> BTreeSet<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    [
        root.join("src/schema"),
        typecore::crate_dir("typecore-model").join("src/schema"),
    ]
    .into_iter()
    .flat_map(|dir| fs::read_dir(dir).expect("the schema folder"))
    .map(|entry| entry.expect("an entry").path())
    .filter_map(|path| path.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
    .filter(|m| {
        !["mod", "drawing", "presentation", "presentation_extensions"].contains(&m.as_str())
    })
    .collect()
}

/// The prefix of a qualified schema name (`p:CT_Shape`).
fn namespace(name: &str) -> &str {
    name.split_once(':').map_or(name, |(prefix, _)| prefix)
}

#[test]
fn every_schema_module_belongs_to_one_family() {
    let shared: BTreeSet<&str> = drawing::PREFIXES.iter().copied().collect();
    let own: BTreeSet<&str> = presentation::PREFIXES.iter().copied().collect();
    assert!(
        shared.is_disjoint(&own),
        "{:?}",
        shared.intersection(&own).collect::<Vec<_>>()
    );
    let modules = modules();
    assert!(!modules.is_empty());
    let unplaced: Vec<&String> = modules
        .iter()
        .filter(|m| !shared.contains(prefix_of(m)) && !own.contains(prefix_of(m)))
        .collect();
    assert!(unplaced.is_empty(), "{unplaced:?}");
    let modelled: BTreeSet<&str> = schema::MODELLED_PREFIXES.iter().copied().collect();
    assert_eq!(modelled, shared.union(&own).copied().collect());
    assert_eq!(
        schema::MODELLED_PREFIXES.len(),
        drawing::PREFIXES.len() + presentation::PREFIXES.len()
    );
}

#[test]
fn each_family_binds_only_its_own_namespaces() {
    for (prefixes, types, tokens, unions) in [
        (
            drawing::PREFIXES,
            drawing::bindings(),
            drawing::token_bindings(),
            drawing::union_bindings(),
        ),
        (
            presentation::PREFIXES,
            presentation::bindings(),
            presentation::token_bindings(),
            presentation::union_bindings(),
        ),
    ] {
        assert!(!types.is_empty());
        let names = types
            .iter()
            .map(|t| t.ct)
            .chain(tokens.iter().map(|t| t.st))
            .chain(unions.iter().map(|u| u.st));
        let strays: Vec<&str> = names
            .filter(|n| !prefixes.contains(&namespace(n)))
            .collect();
        assert!(strays.is_empty(), "{strays:?}");
    }
}

#[test]
fn the_model_tables_are_the_shared_family_then_the_presentation() {
    let joined = |a: Vec<&'static str>, b: Vec<&'static str>| [a, b].concat();
    assert_eq!(
        schema::bindings().iter().map(|t| t.ct).collect::<Vec<_>>(),
        joined(
            drawing::bindings().iter().map(|t| t.ct).collect(),
            presentation::bindings().iter().map(|t| t.ct).collect()
        )
    );
    assert_eq!(
        schema::token_bindings()
            .iter()
            .map(|t| t.st)
            .collect::<Vec<_>>(),
        joined(
            drawing::token_bindings().iter().map(|t| t.st).collect(),
            presentation::token_bindings()
                .iter()
                .map(|t| t.st)
                .collect()
        )
    );
    assert_eq!(
        schema::union_bindings()
            .iter()
            .map(|u| u.st)
            .collect::<Vec<_>>(),
        joined(
            drawing::union_bindings().iter().map(|u| u.st).collect(),
            presentation::union_bindings()
                .iter()
                .map(|u| u.st)
                .collect()
        )
    );
}
