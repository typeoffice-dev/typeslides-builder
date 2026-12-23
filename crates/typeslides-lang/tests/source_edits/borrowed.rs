//! `value_source` over an owner's `Sources`, read by borrow, answers what it answers over the
//! `Files` map of the same deck, for every value of every node.

use std::path::Path;
use typeslides_lang::SLIDES_LANG;

use typecore_doc::{Files, ModuleText, Sources};
use typecore_lang::{ValueSource, value_source};
use typecore_registry::{Child, Node};
use typeslides_doc::{ENTRY, evaluate, read_folder, read_sources};

use crate::source_edits::*;

/// Every value path of `node`: each prop's name and each text child as `children.<i>`.
fn value_paths(node: &Node) -> Vec<Vec<String>> {
    let props = node.props.keys().map(|name| vec![name.clone()]);
    let texts = node
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, Child::Text(_)))
        .map(|(i, _)| vec!["children".to_string(), i.to_string()]);
    props.chain(texts).collect()
}

fn nodes<'t>(node: &'t Node, out: &mut Vec<&'t Node>) {
    out.push(node);
    for c in &node.children {
        if let Child::Node(n) = c {
            nodes(n, out);
        }
    }
}

/// The answer of the values of the tree over `files` and over `sources`, every `stride`-th
/// value of the tree in order; returns how many were compared.
fn compared(files: &Files, sources: &Sources, tree: &Node, stride: usize) -> usize {
    let mut all = Vec::new();
    nodes(tree, &mut all);
    let values: Vec<(&Node, Vec<String>)> = all
        .into_iter()
        .flat_map(|node| value_paths(node).into_iter().map(move |path| (node, path)))
        .collect();
    let mut count = 0;
    for (node, path) in values.iter().step_by(stride) {
        let element = node.path.to_string();
        let by_map: Result<ValueSource, _> =
            value_source(&SLIDES_LANG, files, tree, &element, path);
        let by_sources: Result<ValueSource, _> =
            value_source(&SLIDES_LANG, sources, tree, &element, path);
        assert_eq!(
            format!("{by_map:?}"),
            format!("{by_sources:?}"),
            "{element} {path:?}"
        );
        count += 1;
    }
    count
}

#[test]
fn sources_answer_value_sources_as_the_files_map_does() {
    let files = deck();
    let tree = tree(&files);
    let sources = Sources::from_files(files.clone());
    assert!(compared(&files, &sources, &tree, 1) > 50);
}

#[test]
fn sources_that_released_their_files_answer_as_the_files_map_does() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/feature-deck/deck");
    let files = read_folder(&root).expect("the feature deck reads");
    let tree = evaluate(&files, ENTRY)
        .expect("the feature deck evaluates")
        .root;
    let sources = read_sources(&root, 0).expect("the feature deck reads");
    sources.release();
    assert_eq!(sources.len(), files.len());
    assert!(compared(&files, &sources, &tree, 1) > 500);
}

#[test]
fn a_module_is_read_where_the_sources_hold_it() {
    let sources = Sources::from_files(deck());
    let modules = ModuleText::modules(&sources);
    assert!(!modules.is_empty());
    for (path, bytes) in sources.modules() {
        let (_, listed) = modules
            .iter()
            .find(|(p, _)| *p == path)
            .expect("the module is listed");
        let held = bytes;
        assert!(std::ptr::eq(held.as_ptr(), listed.as_ptr()));
        let read = ModuleText::text(&sources, path).expect("the module reads");
        assert!(matches!(read, std::borrow::Cow::Borrowed(_)));
        assert!(std::ptr::eq(held.as_ptr(), read.as_ptr()));
    }
}
