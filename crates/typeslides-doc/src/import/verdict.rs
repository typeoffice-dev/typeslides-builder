//! The deck-wide verdict (`docs/design/import-restructuring.md`, 「증명」): the restructured
//! deck is printed, built and compared with the literal deck at the form's tier once every
//! rewrite has run, which finds what the local proofs cannot see (two rewrites that collide,
//! a printer that writes a value back otherwise). Each difference names the element or part
//! it lies in, which goes back to its literal form, and the deck is judged again.

use std::cell::Cell;
use std::collections::BTreeMap;

use typecore_doc::Built;
use typecore_registry::{Child, Node, Prop};

use super::ImportOptions;
use super::report::ImportReport;
use super::restructure::holds_narration;
use crate::{ENTRY, build, same_deck};
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_doc::{FieldPath, Tier};

/// How many times the verdict sends elements back before it keeps the literal deck.
const ROUNDS: usize = 8;

/// The tree the verdict settles on, with the build of the deck it prints as.
pub(super) struct Settled {
    pub root: Node,
    /// The build of `root` when the verdict built it: `None` when `root` is the literal tree,
    /// whose build the caller holds, or when no build is held.
    pub built: Option<Built>,
}

/// What the verdict builds from and compares at.
pub(super) struct Judge<'a> {
    pub files: &'a Files,
    pub tier: &'a Tier,
    pub options: &'a ImportOptions,
}

/// The tree to print: `restructured` once the verdict takes it, with what it refused sent
/// back to `baseline`'s form, or `baseline` itself. `literal` is the build of `baseline`
/// ([`build_tree`] with no shared constants), which the caller builds once for every proof.
pub(super) fn settle(
    baseline: &Node,
    restructured: Node,
    shared: &Shared,
    literal: Result<&Built, &DocError>,
    judge: &Judge<'_>,
    report: &mut ImportReport,
) -> Settled {
    let Judge {
        files,
        tier,
        options,
    } = *judge;
    let literal_tree = || Settled {
        root: baseline.clone(),
        built: None,
    };
    let base = match literal {
        Ok(b) => b,
        Err(e) => {
            report.reverted.push(format!(
                "deck: the literal form does not build: {}",
                first_line(e)
            ));
            return literal_tree();
        }
    };
    let mut current = restructured;
    for _ in 0..ROUNDS {
        let built = match build_tree(&current, shared, files, options) {
            Ok(b) => b,
            Err(e) => {
                report.reverted.push(format!(
                    "deck: the restructured form does not build: {}",
                    first_line(&e)
                ));
                return literal_tree();
            }
        };
        let differences = match same_deck(base, &built, tier) {
            Ok(()) => {
                return Settled {
                    root: current,
                    built: Some(built),
                };
            }
            Err(d) => d,
        };
        let mut changed = false;
        for d in &differences {
            if let Some(what) = revert(&mut current, baseline, &d.path) {
                report.reverted.push(format!("{what}: {d}"));
                changed = true;
            }
        }
        if !changed {
            let first = differences
                .first()
                .map(ToString::to_string)
                .unwrap_or_default();
            report
                .reverted
                .push(format!("deck: a difference no element holds: {first}"));
            return literal_tree();
        }
    }
    report
        .reverted
        .push(format!("deck: still different after {ROUNDS} rounds"));
    literal_tree()
}

fn first_line(e: &DocError) -> String {
    e.to_string().lines().next().unwrap_or_default().to_string()
}

/// What R12 writes beside the slides: the shared style constants by name (`styles.ts`) and
/// the deck's own components by name (`components/<name>/`).
#[derive(Debug, Clone, Default)]
pub(super) struct Shared {
    pub styles: BTreeMap<String, BTreeMap<String, Prop>>,
    pub components: BTreeMap<String, Node>,
}

/// Builds the deck a tree prints as, with the style constants its nodes spread and the
/// components they call, beside the deck's other files.
pub(super) fn build_tree(
    root: &Node,
    shared: &Shared,
    files: &Files,
    options: &ImportOptions,
) -> Result<Built, DocError> {
    let mut all = files.clone();
    let printed = typeslides_author::print_deck_composed(
        root,
        &|_| true,
        &shared.styles,
        true,
        &shared.components,
    );
    for (path, source) in printed {
        all.insert(path, source.into_bytes());
    }
    build_files(&all, options)
}

thread_local! {
    /// How many decks this thread built for the import in progress.
    static BUILDS: Cell<usize> = const { Cell::new(0) };
}

/// Builds the deck `files` hold, and counts it: every build an import runs goes through here
/// ([`ImportReport::builds`]).
pub(super) fn build_files(files: &Files, options: &ImportOptions) -> Result<Built, DocError> {
    BUILDS.with(|n| n.set(n.get() + 1));
    build(files, ENTRY, options.fonts.as_ref())
}

/// Starts counting the builds of an import.
pub(super) fn start_counting() {
    BUILDS.with(|n| n.set(0));
}

/// How many decks were built since [`start_counting`].
pub(super) fn builds_counted() -> usize {
    BUILDS.with(Cell::get)
}

/// Sends the element or part a difference lies in back to its form in `baseline`, and names
/// it; `None` when the path names no part, or what it names is already in that form.
fn revert(current: &mut Node, baseline: &Node, path: &FieldPath) -> Option<String> {
    let mut segments = path.0.split('/');
    let (kind, key) = segments.next()?.split_once(':')?;
    let component = match kind {
        "slide" => "Slide",
        "layout" => "Layout",
        "master" => "Master",
        _ => return None,
    };
    let at = find_part(baseline, component, key, &mut Vec::new())?;
    let part = node_mut(current, &at)?;
    let literal = node(baseline, &at)?;
    // A slide whose narration is a call (R15) holds fewer elements than its literal form, and the
    // call holds values of the slide's own props: such a slide goes back as a whole.
    let raised = holds_narration(part) && !holds_narration(literal);
    if !raised
        && let Some(shape) = segments.next().and_then(|s| s.strip_prefix("shape:"))
        && !shape.starts_with('#')
        && let Some(within) = find_key(literal, shape, &mut Vec::new())
    {
        let element = node_mut(part, &within)?;
        let original = node(literal, &within)?;
        if element == original {
            return None;
        }
        *element = original.clone();
        return Some(format!("{kind}:{key}/shape:{shape}"));
    }
    if part == literal {
        return None;
    }
    *part = literal.clone();
    Some(format!("{kind}:{key}"))
}

/// The child indexes from `root` to the part of `component` keyed `key`: a slide by its
/// key, a master and a slide layout by their `id`.
pub(super) fn find_part(
    root: &Node,
    component: &str,
    key: &str,
    at: &mut Vec<usize>,
) -> Option<Vec<usize>> {
    for (i, child) in root.children.iter().enumerate() {
        let Child::Node(n) = child else { continue };
        at.push(i);
        let named = match n.component.as_str() {
            "Slide" => n.key.as_deref(),
            "Layout" | "Master" => match n.props.get("id") {
                Some(Prop::String(s)) => Some(s.as_str()),
                _ => None,
            },
            _ => None,
        };
        if n.component == component && named == Some(key) {
            return Some(at.clone());
        }
        if let Some(found) = find_part(n, component, key, at) {
            return Some(found);
        }
        at.pop();
    }
    None
}

/// The child indexes from `part` to its element keyed `key`, groups searched.
pub(super) fn find_key(part: &Node, key: &str, at: &mut Vec<usize>) -> Option<Vec<usize>> {
    for (i, child) in part.children.iter().enumerate() {
        let Child::Node(n) = child else { continue };
        at.push(i);
        if n.key.as_deref() == Some(key) {
            return Some(at.clone());
        }
        if n.component == "Group"
            && let Some(found) = find_key(n, key, at)
        {
            return Some(found);
        }
        at.pop();
    }
    None
}

fn node<'n>(root: &'n Node, at: &[usize]) -> Option<&'n Node> {
    let Some((first, rest)) = at.split_first() else {
        return Some(root);
    };
    match root.children.get(*first)? {
        Child::Node(n) => node(n, rest),
        Child::Text(_) => None,
    }
}

pub(super) fn node_mut<'n>(root: &'n mut Node, at: &[usize]) -> Option<&'n mut Node> {
    let Some((first, rest)) = at.split_first() else {
        return Some(root);
    };
    match root.children.get_mut(*first)? {
        Child::Node(n) => node_mut(n, rest),
        Child::Text(_) => None,
    }
}
