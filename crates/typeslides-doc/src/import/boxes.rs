//! R13 and its proof P2 (`docs/design/import-restructuring.md`, R13 and 「증명」): the runs
//! [`place_boxes`] proposes are put in every slide, slide layout and master at once, and the
//! deck is built twice, with the import's fonts and by estimate (「글꼴 독립」). A `Box` stays
//! where both builds write what the deck wrote without it at the form's tier.
//!
//! A difference inside a `Box` refuses its form, and the run takes its next form in the next
//! round; a run whose last form (stated sizes, exact by rule 1) is refused is split at the
//! members the difference names (「되돌림 단위」). A difference in a part that names no
//! member of its `Box`es refuses every `Box` of the part.

use std::collections::{BTreeMap, BTreeSet};

use typecore_doc::Built;
use typecore_registry::{Child, Node, Prop};
use typeslides_registry::Registry;
use typeslides_registry::restructure::{Placed, Rewrite, Styles, place_boxes_with};

use super::ImportOptions;
use super::report::ImportReport;
use super::verdict::{Shared, build_tree};
use crate::same_deck;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_doc::Tier;
use typeslides_registry::PRESENTATION_COMPONENTS;

/// How many rounds of refusals R13 runs before it keeps the deck without `Box`es.
const ROUNDS: usize = 24;

/// The parts R13 places shapes in.
const PARTS: &[&str] = &["Slide", "Layout", "Master"];

/// `settled` with the `Box`es both builds keep, and the count of what they place. `base` is the
/// build of `settled` with the import's fonts, which the caller holds from the verdict.
pub(super) fn place(
    settled: Node,
    shared: &Shared,
    base: &Built,
    files: &Files,
    tier: &Tier,
    options: &ImportOptions,
    report: &mut ImportReport,
) -> Node {
    let estimate = ImportOptions {
        fonts: None,
        ..options.clone()
    };
    // With no fonts the build "with the import's fonts" is the build by estimate: one build
    // stands for both.
    let fonts_differ = options.fonts.is_some();
    let builds = |root: &Node| -> Result<(Built, Option<Built>), DocError> {
        Ok((
            build_tree(root, shared, files, options)?,
            if fonts_differ {
                Some(build_tree(root, shared, files, &estimate)?)
            } else {
                None
            },
        ))
    };
    let base_estimate = if fonts_differ {
        match build_tree(&settled, shared, files, &estimate) {
            Ok(b) => Some(b),
            Err(_) => return settled,
        }
    } else {
        None
    };
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    // A deck's own component writes the element it returns, as a library component does.
    let library = |c: &str| {
        registry
            .meta(c)
            .and_then(|m| m.expands_to)
            .or_else(|| super::forms::placeable(&shared.components, c).then_some("Shape"))
    };
    let mut skip: BTreeSet<String> = BTreeSet::new();
    let mut forms: BTreeMap<String, usize> = BTreeMap::new();
    for _ in 0..ROUNDS {
        let (candidate, placed) = propose(&settled, &skip, &forms, &library, &shared.styles);
        if placed.is_empty() {
            // Nothing is left to propose: every run P2 refused is split down to nothing.
            count_kept(report, &skip, &forms);
            return settled;
        }
        let differences = match builds(&candidate) {
            Ok((fonts, estimated)) => {
                let mut all = same_deck(base, &fonts, tier).err().unwrap_or_default();
                if let (Some(base), Some(estimated)) = (&base_estimate, &estimated) {
                    all.extend(same_deck(base, estimated, tier).err().unwrap_or_default());
                }
                all
            }
            Err(e) => {
                // A build that refuses the boxes names the module it refuses them in.
                let files = refused_files(&e);
                let mut any = false;
                for (part, boxes) in &placed {
                    if files.is_empty() || files.contains(&part.file) {
                        for b in boxes.boxes.values() {
                            skip.extend(b.members.iter().cloned());
                        }
                        any = true;
                    }
                }
                if !any {
                    break;
                }
                continue;
            }
        };
        if differences.is_empty() {
            let boxed: usize = placed
                .iter()
                .flat_map(|(_, p)| p.boxes.values())
                .map(|b| b.members.len())
                .sum();
            report.count(Rewrite::Boxes).applied += boxed;
            count_kept(report, &skip, &forms);
            return candidate;
        }
        let mut progressed = false;
        for d in &differences {
            let mut segments = d.path.0.split('/');
            let Some(part) = segments.next() else {
                continue;
            };
            let Some((_, placed)) = placed.iter().find(|(p, _)| p.path == part) else {
                continue;
            };
            let named = segments
                .next()
                .and_then(|s| s.strip_prefix("shape:"))
                .and_then(|key| {
                    placed
                        .boxes
                        .iter()
                        .find(|(k, b)| *k == key || b.members.iter().any(|m| m == key))
                        .map(|(k, b)| (k.clone(), b.clone(), key.to_string()))
                });
            match named {
                Some((_, b, _)) if b.form + 1 < b.forms => {
                    let refused = forms.entry(b.run.clone()).or_default();
                    if *refused == b.form {
                        *refused += 1;
                        progressed = true;
                    }
                }
                Some((box_key, b, key)) => {
                    // The last form is refused: the run splits at the member, or loses the
                    // `Box` when the difference names the `Box` itself.
                    let at = if key == box_key { b.run.clone() } else { key };
                    progressed |= skip.insert(at);
                }
                None => {
                    for b in placed.boxes.values() {
                        for m in &b.members {
                            progressed |= skip.insert(m.clone());
                        }
                    }
                }
            }
        }
        if !progressed {
            break;
        }
    }
    report
        .count(Rewrite::Boxes)
        .keep("no proposal both builds keep");
    settled
}

/// A part R13 proposed `Box`es in: its path as [`same_deck`] names it, and its module.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct PartAt {
    path: String,
    file: String,
}

/// `root` with R13's candidates in every part, and what was proposed in each.
fn propose(
    root: &Node,
    skip: &BTreeSet<String>,
    forms: &BTreeMap<String, usize>,
    library: &dyn Fn(&str) -> Option<&'static str>,
    styles: &Styles,
) -> (Node, Vec<(PartAt, Placed)>) {
    let mut out = root.clone();
    let mut placed = Vec::new();
    walk(&mut out, skip, forms, library, styles, &mut placed);
    (out, placed)
}

fn walk(
    node: &mut Node,
    skip: &BTreeSet<String>,
    forms: &BTreeMap<String, usize>,
    library: &dyn Fn(&str) -> Option<&'static str>,
    styles: &Styles,
    placed: &mut Vec<(PartAt, Placed)>,
) {
    if PARTS.contains(&node.component.as_str())
        && let Some(at) = part_at(node)
    {
        let mut p = place_boxes_with(node, skip, forms, library, styles);
        if let Some(part) = p.part.take() {
            *node = part;
            placed.push((at, p));
        }
    }
    for child in &mut node.children {
        if let Child::Node(n) = child
            && n.component != "Box"
        {
            walk(n, skip, forms, library, styles, placed);
        }
    }
}

/// A part's path as [`same_deck`] names it (`slide:<key>`, `layout:<id>`, `master:<id>`) and
/// the module it is printed in.
fn part_at(part: &Node) -> Option<PartAt> {
    let path = match part.component.as_str() {
        "Slide" => format!("slide:{}", part.key.as_deref()?),
        "Layout" | "Master" => {
            let Some(Prop::String(id)) = part.props.get("id") else {
                return None;
            };
            format!("{}:{id}", part.component.to_lowercase())
        }
        _ => return None,
    };
    let file = typeslides_author::module_file(part).unwrap_or_default();
    Some(PartAt { path, file })
}

/// The modules a refused build names its errors in.
fn refused_files(e: &DocError) -> BTreeSet<String> {
    match e {
        DocError::Model(found) => found
            .iter()
            .filter(|d| d.is_error())
            .filter_map(|d| Some(d.source.as_ref()?.file.clone()))
            .collect(),
        _ => BTreeSet::new(),
    }
}

fn count_kept(report: &mut ImportReport, skip: &BTreeSet<String>, forms: &BTreeMap<String, usize>) {
    let count = report.count(Rewrite::Boxes);
    for _ in skip {
        count.keep("P2");
    }
    let refused: usize = forms.values().sum();
    if refused > 0 {
        *count
            .reasons
            .entry("forms P2 refused before the one kept".into())
            .or_default() += refused;
    }
}
