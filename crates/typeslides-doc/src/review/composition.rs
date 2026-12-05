//! The composition checks of a slide whose plan states an intent
//! (`docs/design/agent-authoring.md`, accessibility diagnostics, last paragraph):
//! `comparison-unequal` for `equal-comparison` and `focus-competing` for `focal-claim`.

use std::collections::{BTreeMap, BTreeSet};

use typecore_doc::Built;
use typecore_layout::{LayoutNode, NodeKind};
use typecore_registry::Code;
use typecore_registry::layout::{Element, PlanKey};
use typeslides_registry::plan::PatternIntent;

use super::access::{Calls, Inputs, Raw, is_title, library_calls};
use super::inventory::{Item, Slide};
use super::layout::cm;
use super::rhythm::{container, fnv1a};

/// The checks the slide's planned intent asks for.
pub(super) fn run(slide: &Slide<'_>, built: &Built, inputs: Inputs, raw: &mut Vec<Raw>) {
    match inputs.intent {
        Some(PatternIntent::EqualComparison) => comparison(slide, built, inputs.tolerance, raw),
        Some(PatternIntent::FocalClaim) => focus(slide, raw),
        _ => {}
    }
}

/// `focus-competing`: the largest drawn text size outside the title, used by two elements or
/// more. Each of them is reported.
fn focus(slide: &Slide<'_>, raw: &mut Vec<Raw>) {
    // Sizes in twentieths of a point, so two sizes read as one when they draw alike.
    let sized: Vec<(&Item<'_>, i64)> = slide
        .items
        .iter()
        .filter(|i| i.has_text() && !is_title(i))
        .filter_map(|i| {
            let largest = i
                .text
                .iter()
                .flat_map(|t| &t.runs)
                .filter(|r| !r.text.trim().is_empty())
                .map(|r| (r.size * 20.0).round() as i64)
                .max()?;
            Some((i, largest))
        })
        .collect();
    let Some(top) = sized.iter().map(|(_, s)| *s).max() else {
        return;
    };
    let competing: Vec<&Item<'_>> = sized
        .iter()
        .filter(|(_, s)| *s == top)
        .map(|(i, _)| *i)
        .collect();
    if competing.len() < 2 {
        return;
    }
    let size = format!("{}pt", top as f64 / 20.0);
    for item in &competing {
        raw.push(
            Raw::new(
                Code::FocusCompeting,
                Some(item),
                format!(
                    "slide {:?}: {} elements draw text at {size}, the largest size outside the title, on a slide meant to hold one claim",
                    slide.key,
                    competing.len()
                ),
            )
            .actual(size.clone()),
        );
    }
}

/// What a compared item is made of: the library calls and the preset shapes under it.
#[derive(Debug, Default, PartialEq, Eq)]
struct Makeup {
    library: BTreeMap<String, usize>,
    presets: BTreeMap<String, usize>,
}

/// One item of the compared `Box`: its layout node and the elements under it.
struct Compared<'s, 'd> {
    node: &'s LayoutNode<PlanKey, Element>,
    items: Vec<&'s Item<'d>>,
}

impl Compared<'_, '_> {
    fn makeup(&self, calls: &Calls<'_>) -> Makeup {
        let mut out = Makeup::default();
        let mut seen = BTreeSet::new();
        for item in &self.items {
            if let Some(element) = item.site.map(|s| &s.site)
                && let Some(source) = element.source.as_ref()
                && let Some(name) = calls.get(source)
                && seen.insert((source, element.element.as_ref().map(|e| &e.path)))
            {
                *out.library.entry((*name).to_string()).or_default() += 1;
            }
            if let Some(preset) = &item.preset {
                *out.presets.entry(preset.clone()).or_default() += 1;
            }
        }
        out
    }

    /// The item's structure fingerprint: its nested containers, the library components and
    /// the placeholder types under it.
    fn fingerprint(&self, calls: &Calls<'_>) -> u64 {
        let library: Vec<String> = self.makeup(calls).library.into_keys().collect();
        let mut placeholders: Vec<&str> = self
            .items
            .iter()
            .filter(|i| i.has_text())
            .filter_map(|i| i.placeholder.as_ref().map(|(ty, _)| ty.as_str()))
            .collect();
        placeholders.sort_unstable();
        fnv1a(&format!(
            "{} library [{}] placeholders [{}]",
            structure(self.node),
            library.join(" "),
            placeholders.join(" ")
        ))
    }

    /// The width of the elements under the item taken together.
    fn width(&self) -> Option<i64> {
        let frames: Vec<_> = self.items.iter().filter_map(|i| i.frame).collect();
        let left = frames.iter().map(|f| f.x).min()?;
        let right = frames.iter().map(|f| f.right()).max()?;
        Some(right - left)
    }
}

/// The nested containers of a node as one line.
fn structure(node: &LayoutNode<PlanKey, Element>) -> String {
    match &node.kind {
        NodeKind::Leaf(_) => "leaf".to_string(),
        NodeKind::Container(children) => format!(
            "{}[{}]",
            container(node),
            children.iter().map(structure).collect::<Vec<_>>().join(",")
        ),
    }
}

fn leaf_locations(node: &LayoutNode<PlanKey, Element>, out: &mut BTreeSet<Vec<usize>>) {
    match &node.kind {
        NodeKind::Leaf(el) => {
            out.insert(el.location.clone());
        }
        NodeKind::Container(children) => children.iter().for_each(|c| leaf_locations(c, out)),
    }
}

/// `comparison-unequal`: the compared items are the children of the slide's first top-level
/// `Box` that has two children or more whose makeup (library components, preset shapes) is
/// the same. They are reported when their widths differ by more than the policy's
/// `alignmentTolerance` (not checked where the policy gives none) or their structure
/// fingerprints differ.
fn comparison(slide: &Slide<'_>, built: &Built, tolerance: Option<i64>, raw: &mut Vec<Raw>) {
    let Some(root) = slide.plan else {
        return;
    };
    let NodeKind::Container(boxes) = &root.kind else {
        return;
    };
    let calls = library_calls(built);
    for top in boxes {
        let NodeKind::Container(children) = &top.kind else {
            continue;
        };
        if children.len() < 2 {
            continue;
        }
        let compared: Vec<Compared<'_, '_>> = children
            .iter()
            .map(|node| {
                let mut at = BTreeSet::new();
                leaf_locations(node, &mut at);
                Compared {
                    node,
                    items: slide
                        .items
                        .iter()
                        .filter(|i| at.contains(&i.location))
                        .collect(),
                }
            })
            .collect();
        let first = compared[0].makeup(&calls);
        if compared.iter().skip(1).any(|c| c.makeup(&calls) != first) {
            continue;
        }
        let at = compared.iter().find_map(|c| c.items.first().copied());
        let widths: Vec<Option<i64>> = compared.iter().map(Compared::width).collect();
        if let Some(tolerance) = tolerance
            && let Some(known) = widths.iter().copied().collect::<Option<Vec<i64>>>()
            && let (Some(min), Some(max)) = (known.iter().min(), known.iter().max())
            && max - min > tolerance
        {
            raw.push(
                Raw::new(
                    Code::ComparisonUnequal,
                    at,
                    format!(
                        "slide {:?}: the compared items are {} wide, which differ by more than {}",
                        slide.key,
                        known.iter().map(|w| cm(*w)).collect::<Vec<_>>().join(", "),
                        cm(tolerance)
                    ),
                )
                .actual(known.iter().map(|w| cm(*w)).collect::<Vec<_>>().join(", "))
                .expected(["flexGrow: 1", "flexBasis: 0"]),
            );
        }
        let prints: Vec<u64> = compared.iter().map(|c| c.fingerprint(&calls)).collect();
        if prints.iter().any(|p| *p != prints[0]) {
            raw.push(
                Raw::new(
                    Code::ComparisonUnequal,
                    at,
                    format!(
                        "slide {:?}: the compared items do not share one structure",
                        slide.key
                    ),
                )
                .actual(
                    prints
                        .iter()
                        .map(|p| format!("{p:016x}"))
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
            );
        }
        return;
    }
}
