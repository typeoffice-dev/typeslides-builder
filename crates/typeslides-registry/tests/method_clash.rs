//! The presentation's registry wraps the shared one ([`typecore_registry::Registry`]) and
//! reaches its methods through `Deref`, so it never defines a method of the same name: a call
//! would reach the wrapper's and the shared one would be shadowed without notice. This lists
//! the methods of every inherent `impl Registry` block of both crates and fails on a name both
//! define.

#[path = "../../typeslides-model/tests/typecore/mod.rs"]
mod typecore;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Every `.rs` file under `dir`.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir)
        .expect("the source folder reads")
        .flatten()
    {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The methods the inherent `impl Registry` blocks of `text` define, at the block's own level:
/// those that take `self`, which a call through `Deref` reaches. An associated function such as
/// `new` is named by its type and so never shadowed.
fn methods_in(text: &str, out: &mut BTreeSet<String>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut inside = false;
    for (i, line) in lines.iter().enumerate() {
        if line.starts_with("impl Registry {") {
            inside = true;
            continue;
        }
        if inside && line.starts_with('}') {
            inside = false;
            continue;
        }
        if !inside {
            continue;
        }
        let Some(rest) = line.strip_prefix("    ") else {
            continue;
        };
        let rest = rest
            .trim_start_matches("pub ")
            .trim_start_matches("pub(crate) ")
            .trim_start_matches("pub(super) ")
            .trim_start_matches("const ")
            .trim_start_matches("async ");
        let Some(signature) = rest.strip_prefix("fn ") else {
            continue;
        };
        // The parameters, which may run over several lines, up to the first `)`.
        let mut parameters = signature.to_string();
        let mut next = i + 1;
        while !parameters.contains(')') && next < lines.len() {
            parameters.push_str(lines[next]);
            next += 1;
        }
        let parameters = parameters.split(')').next().unwrap_or_default();
        if parameters.contains("self") {
            let name: String = signature
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            out.insert(name);
        }
    }
}

/// The methods of the inherent `impl Registry` blocks under the source folder `src`.
fn methods(src: &Path) -> BTreeSet<String> {
    let mut files = Vec::new();
    sources(src, &mut files);
    let mut out = BTreeSet::new();
    for file in files {
        methods_in(
            &fs::read_to_string(&file).expect("a source reads"),
            &mut out,
        );
    }
    out
}

#[test]
fn the_wrapper_defines_no_method_the_shared_registry_has() {
    let shared = methods(&typecore::crate_dir("typecore-registry").join("src"));
    let wrapper = methods(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    for name in ["type_of", "component_name", "xml_from_node_with"] {
        assert!(shared.contains(name), "the shared registry lists {name}");
    }
    for name in ["component_names", "accepted", "xml_from_node"] {
        assert!(wrapper.contains(name), "the wrapper lists {name}");
    }
    let both: Vec<&String> = shared.intersection(&wrapper).collect();
    assert!(both.is_empty(), "both registries define {both:?}");
}

#[test]
fn a_method_both_define_is_found() {
    let mut shared = BTreeSet::new();
    methods_in(
        "impl Registry {\n    pub fn type_of(&self) {}\n}\n",
        &mut shared,
    );
    let mut wrapper = BTreeSet::new();
    methods_in(
        "impl Registry {\n    pub(crate) fn type_of(&self) {}\n    fn other(&self) {}\n}\n",
        &mut wrapper,
    );
    assert_eq!(
        shared.intersection(&wrapper).collect::<Vec<_>>(),
        ["type_of"]
    );
}
