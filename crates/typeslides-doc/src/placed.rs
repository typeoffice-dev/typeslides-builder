//! Where a diagnostic stands as a person reading the deck finds it ([`place_diagnostics`]):
//! the slide by its number and the element by its component and its words, with no file name
//! or source position. The viewer places the errors of a deck that did not build with it, so it
//! lives below the language tools.

use std::collections::HashMap;
use std::sync::Arc;

use typecore_doc::{DiagnosticPlace, ElementDescription, PlacedDiagnostic};
use typecore_registry::{Child, Diagnostic, Node, PathStep, Prop};

/// How many characters of an element's words a placed diagnostic holds
/// ([`ElementDescription::words`]).
pub const DESCRIBED_WORDS: usize = 40;

/// Each of `diagnostics` with where it stands in the deck `root` is the evaluated tree of (a
/// build that failed keeps it: `typeslides_doc::Memo::evaluated`), in the order given.
///
/// A diagnostic is placed by the element it names, on the slide whose element path its own
/// path starts with; one that names none, by its source position, on the slide whose element
/// was written around it, else on the one slide written in its file. What none of these
/// places stands on no slide. The element is the one at the diagnostic's path in `root`; a
/// component the JSX runtime refused, which no evaluation placed, is described by the
/// diagnostic's own record of it.
#[must_use]
pub fn place_diagnostics(root: &Node, diagnostics: &[Arc<Diagnostic>]) -> Vec<PlacedDiagnostic> {
    let slides = Slides::of(root);
    diagnostics
        .iter()
        .map(|d| PlacedDiagnostic {
            diagnostic: Arc::clone(d),
            place: place_of(d, &slides),
        })
        .collect()
}

/// The deck's slides, found once for a list of diagnostics, with the slide each element path
/// and each file leads to, so placing one diagnostic costs its path's depth, not the deck.
struct Slides<'n> {
    /// Every slide in deck order, with its key.
    list: Vec<(&'n Node, String)>,
    /// A slide's number in `list` by its element path.
    by_path: HashMap<&'n [PathStep], usize>,
    /// The numbers of the slides written in a file, in deck order, by the file.
    by_file: HashMap<&'n str, Vec<usize>>,
}

impl<'n> Slides<'n> {
    fn of(root: &'n Node) -> Self {
        let list = slide_nodes(root);
        let mut by_path = HashMap::with_capacity(list.len());
        let mut by_file: HashMap<&str, Vec<usize>> = HashMap::new();
        for (at, (slide, _)) in list.iter().enumerate() {
            by_path.entry(slide.path.0.as_slice()).or_insert(at);
            if let Some(source) = &slide.source {
                by_file.entry(source.file.as_str()).or_default().push(at);
            }
        }
        Slides {
            list,
            by_path,
            by_file,
        }
    }

    /// The first slide in deck order whose element path `path` starts with. Slides do not
    /// hold slides, so at most one of its leading steps is a slide's path.
    fn holding(&self, path: &[PathStep]) -> Option<usize> {
        (1..=path.len())
            .filter_map(|end| self.by_path.get(&path[..end]).copied())
            .min()
    }
}

/// Every slide element of the evaluated tree in deck order, with the key the deck gives the
/// slide: its JSX key, else `slide<n>` by its place among the deck's slides.
pub fn slide_nodes(root: &Node) -> Vec<(&Node, String)> {
    fn walk<'n>(node: &'n Node, out: &mut Vec<(&'n Node, String)>) {
        if node.component == "Slide" {
            let key = node
                .key
                .clone()
                .unwrap_or_else(|| format!("slide{}", out.len() + 1));
            out.push((node, key));
            return;
        }
        for child in node.children.iter() {
            if let Child::Node(n) = child {
                walk(n, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out
}

fn place_of(d: &Diagnostic, slides: &Slides<'_>) -> DiagnosticPlace {
    let unplaced = DiagnosticPlace {
        page: None,
        page_key: None,
        element: None,
    };
    if let Some(element) = d.element.as_ref().filter(|e| !e.path.is_empty()) {
        let Some(at) = slides.holding(&element.path.0) else {
            return unplaced;
        };
        let (slide, key) = &slides.list[at];
        let described = if element.path == slide.path {
            None
        } else {
            Some(node_at(slide, &element.path.0).map_or_else(
                || ElementDescription {
                    component: element.component.clone(),
                    key: element.key.clone(),
                    words: None,
                },
                describe_element,
            ))
        };
        return DiagnosticPlace {
            page: Some(at + 1),
            page_key: Some(key.clone()),
            element: described,
        };
    }
    let Some(source) = &d.source else {
        return unplaced;
    };
    let in_file = slides
        .by_file
        .get(source.file.as_str())
        .map_or(&[][..], Vec::as_slice);
    let written_around = in_file.iter().copied().find(|&at| {
        slides.list[at].0.source.as_ref().is_some_and(|s| {
            (s.line, s.column) <= (source.line, source.column)
                && (source.end_line, source.end_column) <= (s.end_line, s.end_column)
        })
    });
    match written_around.or(match in_file {
        [only] => Some(*only),
        _ => None,
    }) {
        Some(at) => DiagnosticPlace {
            page: Some(at + 1),
            page_key: Some(slides.list[at].1.clone()),
            element: None,
        },
        None => unplaced,
    }
}

/// The node at `path` under `node`, which holds it: one child looked for at each level.
fn node_at<'n>(node: &'n Node, path: &[PathStep]) -> Option<&'n Node> {
    if node.path.0 == path {
        return Some(node);
    }
    node.children.iter().find_map(|child| match child {
        Child::Node(n) if path.starts_with(&n.path.0) => node_at(n, path),
        _ => None,
    })
}

/// `node` as [`ElementDescription`] describes it.
fn describe_element(node: &Node) -> ElementDescription {
    fn words_of(node: &Node, out: &mut Vec<String>) {
        for prop in node.props.values() {
            run_text(prop, out);
        }
        for child in node.children.iter() {
            match child {
                Child::Text(text) => out.push(text.clone()),
                Child::Node(n) => words_of(n, out),
            }
        }
    }
    // The runs a text body prop writes (`{ r: [{ t: "..." }] }`).
    fn run_text(prop: &Prop, out: &mut Vec<String>) {
        match prop {
            Prop::Object(fields) => {
                for (name, value) in fields {
                    match value {
                        Prop::String(text) if name == "t" => out.push(text.clone()),
                        other => run_text(other, out),
                    }
                }
            }
            Prop::List(items) => items.iter().for_each(|p| run_text(p, out)),
            Prop::Null | Prop::Bool(_) | Prop::Number(_) | Prop::String(_) => {}
        }
    }
    let mut parts = Vec::new();
    words_of(node, &mut parts);
    let joined = parts.join(" ");
    let words: String = joined
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(DESCRIBED_WORDS)
        .collect();
    ElementDescription {
        component: node.component.clone(),
        key: node.key.clone(),
        words: (!words.is_empty()).then_some(words),
    }
}
