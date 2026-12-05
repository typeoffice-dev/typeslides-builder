//! The normalisations an import was asked for, applied to the literal tree before the
//! rewrites run: the deck-wide verdict judges the restructured deck against this tree, since
//! a normalisation changes what the deck writes on purpose.

use typecore_registry::{Child, Node, Prop};
use typeslides_model::deck::Deck;
use typeslides_registry::Registry;
use typeslides_registry::restructure::{PART_COMPONENTS, Rewrite, SHAPE_COMPONENTS};

use super::Normalisations;
use super::report::ImportReport;
use crate::lint::{master_of_layout, theme_colors};

/// `root` with the normalisations `asked` applied, each counted in `report`.
pub(super) fn normalise(
    registry: &Registry,
    root: &Node,
    deck: &Deck,
    asked: &Normalisations,
    report: &mut ImportReport,
) -> Node {
    if *asked == Normalisations::default() {
        return root.clone();
    }
    let mut out = root.clone();
    let mut masters = 0;
    for child in &mut out.children {
        let Child::Node(part) = child else { continue };
        // The theme colors a part's hex colors are matched against: its master's.
        let slots = match part.component.as_str() {
            "Master" => {
                let s = deck.masters.get(masters).map(|m| theme_colors(&m.theme));
                masters += 1;
                s
            }
            "Slide" => match part.props.get("layout") {
                Some(Prop::String(layout)) => {
                    master_of_layout(deck, layout).map(|m| theme_colors(&deck.masters[m].theme))
                }
                _ => None,
            },
            _ => None,
        };
        normalise_tree(
            registry,
            part,
            asked,
            slots.as_deref().unwrap_or(&[]),
            report,
        );
    }
    out
}

fn normalise_tree(
    registry: &Registry,
    node: &mut Node,
    asked: &Normalisations,
    slots: &[(&str, String)],
    report: &mut ImportReport,
) {
    if PART_COMPONENTS.contains(&node.component.as_str()) && asked.merge_cards {
        let at = registry.shape_tree_entries(node);
        let entries: Vec<Child> = at.iter().map(|&i| node.children[i].clone()).collect();
        if let Some((merged, n)) = registry.merge_cards(&entries) {
            let mut children: Vec<Child> = Vec::new();
            let mut placed = false;
            for (i, c) in node.children.iter().enumerate() {
                if at.contains(&i) {
                    if !placed {
                        children.extend(merged.iter().cloned());
                        placed = true;
                    }
                } else {
                    children.push(c.clone());
                }
            }
            node.children = children.into();
            report.count(Rewrite::Cards).applied += n;
        }
    }
    let element = SHAPE_COMPONENTS.contains(&node.component.as_str());
    if element {
        if asked.proofing
            && let Some((out, n)) = registry.drop_proofing(node)
        {
            *node = out;
            report.count(Rewrite::Proofing).applied += n;
        }
        if !asked.names.is_empty()
            && let Some(out) = registry.drop_name(node, &asked.names)
        {
            *node = out;
            report.count(Rewrite::Names).applied += 1;
        }
    }
    if asked.theme_colours
        && !slots.is_empty()
        && node.component != "Theme"
        && node.component != "ThemeOverride"
        && let Some((out, n)) = registry.theme_slots(node, slots)
    {
        node.props = out.props;
        report.count(Rewrite::ThemeSlots).applied += n;
    }
    for child in &mut node.children {
        if let Child::Node(n) = child {
            normalise_tree(registry, n, asked, slots, report);
        }
    }
}
