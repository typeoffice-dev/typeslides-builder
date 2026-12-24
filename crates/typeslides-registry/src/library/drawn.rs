//! What a design drew for a sample call, read for the checks and the catalog
//! (`docs/design/component-model.md`, conformance checks and the design record): whether a
//! slide pattern's design lays its body out in its area and fills the placeholders its
//! contract names (`design-placement`), and the facets that set designs apart, computed from
//! the tree.
//!
//! The tree read is what the design itself drew: a native design's expansion, or the roots a
//! tree design's function returned under one node, the library calls in it not expanded.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;

use super::subject::{PlaceholderNeeds, SampleRole, Subject};
use crate::contract::{ComponentContract, DesignMeta, RoleKind};
use typecore_registry::layout::BOX;
use typecore_registry::node::{Child, Node, Prop};

/// The placeholder type an element fills, where it fills one.
fn fills(node: &Node) -> Option<String> {
    filled_placeholder(node).map(|(ty, _)| ty)
}

/// The `(type, idx)` of the placeholder an element fills, where it fills one: a placeholder
/// component states its type (and its `idx`), any other element names its placeholder in the
/// `placeholder` prop. `idx` is `None` where the element states none.
pub fn filled_placeholder(node: &Node) -> Option<(String, Option<u32>)> {
    let typed = |name: &str| Some((name.to_string(), None));
    let idx_of = |props: &BTreeMap<String, Prop>| match props.get("idx") {
        Some(Prop::Number(n)) => Some(*n as u32),
        _ => None,
    };
    match node.component.as_str() {
        "Title" => typed("title"),
        "CenteredTitle" => typed("ctrTitle"),
        "Subtitle" => typed("subTitle"),
        "Footer" => typed("ftr"),
        "SlideNumber" => typed("sldNum"),
        "DateTime" => typed("dt"),
        "Placeholder" => match node.props.get("type") {
            Some(Prop::String(t)) => Some((t.clone(), idx_of(&node.props))),
            _ => None,
        },
        _ => match node.props.get("placeholder") {
            Some(Prop::Object(p)) => match p.get("type") {
                Some(Prop::String(t)) => Some((t.clone(), idx_of(p))),
                _ => Some(("obj".to_string(), idx_of(p))),
            },
            _ => None,
        },
    }
}

/// The type of the placeholder an element is, written either way an element can name it: as
/// [`filled_placeholder`] reads it, or in a shape's `nvSpPr.nvPr.ph` as a file states it.
pub fn written_placeholder(node: &Node) -> Option<String> {
    let stated = || {
        let Some(Prop::Object(nv)) = node.props.get("nvSpPr") else {
            return None;
        };
        let Some(Prop::Object(pr)) = nv.get("nvPr") else {
            return None;
        };
        match pr.get("ph") {
            Some(Prop::Object(ph)) => match ph.get("type") {
                Some(Prop::String(kind)) => Some(kind.clone()),
                _ => Some("obj".to_string()),
            },
            _ => None,
        }
    };
    fills(node).or_else(stated)
}

/// The `(type, idx)` of a `Box`'s `area`.
fn area_of(node: &Node) -> Option<(String, Option<u32>)> {
    let Some(Prop::Object(area)) = node.props.get("area") else {
        return None;
    };
    let Some(Prop::Object(p)) = area.get("placeholder") else {
        return None;
    };
    let ty = match p.get("type") {
        Some(Prop::String(t)) => t.clone(),
        _ => return None,
    };
    let idx = match p.get("idx") {
        Some(Prop::Number(n)) => Some(*n as u32),
        _ => None,
    };
    Some((ty, idx))
}

/// Whether every length of an `inset` is zero: a box spanning its whole container, which
/// states no number of the master.
fn zero_inset(prop: &Prop) -> bool {
    match prop {
        Prop::Number(n) => *n == 0.0,
        Prop::String(s) => s.split_whitespace().all(|part| {
            let digits = part.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
            digits.parse::<f64>().is_ok_and(|n| n == 0.0)
        }),
        _ => false,
    }
}

/// What a slide pattern's design breaks of the placement rule: its body is a `Box` laid out
/// in its contract's area (or one spanning the whole slide), no element writes a `frame` or a
/// non-zero absolute `inset`, and the placeholders it fills are the ones its contract names, as
/// often as it names them.
/// Empty for a design that keeps it.
pub(crate) fn placement(wanted: Option<&PlaceholderNeeds>, drawn: &Node) -> Vec<String> {
    let mut out = Vec::new();
    let Some(wanted) = wanted else {
        return vec!["a slide pattern names no placeholders".into()];
    };
    let mut filled = Vec::new();
    let roots: Vec<&Node> = drawn
        .children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => Some(&**n),
            Child::Text(_) => None,
        })
        .collect();
    for root in roots {
        if let Some(ty) = fills(root) {
            filled.push(ty);
        } else if root.component == BOX {
            match area_of(root) {
                Some((ty, idx)) => {
                    let declared = wanted.area.as_ref().map(|(t, i)| (t.clone(), Some(*i)));
                    if declared.as_ref() != Some(&(ty.clone(), idx)) {
                        out.push(format!(
                            "lays its body out in placeholder {ty} {idx:?}, not in its contract's area {:?}",
                            wanted.area
                        ));
                    }
                }
                None if root.props.get("inset").is_some_and(zero_inset)
                    && root.props.get("position") == Some(&Prop::String("absolute".into())) => {}
                None => out.push("its body Box takes no area".into()),
            }
        } else {
            out.push(format!(
                "draws {} outside its placeholders and its body Box",
                root.component
            ));
        }
        walk(root, &mut |n| {
            if n.props.contains_key("frame") {
                out.push(format!("its {} writes a frame", n.component));
            }
            if let Some(inset) = n.props.get("inset")
                && !zero_inset(inset)
            {
                out.push(format!("its {} writes an inset", n.component));
            }
            if !std::ptr::eq(n, root)
                && let Some(ty) = fills(n)
            {
                filled.push(ty);
            }
        });
    }
    // Each placeholder type as often as it is filled: two content columns fill two bodies.
    filled.sort();
    let mut named = wanted.fills.clone();
    named.sort();
    if filled != named {
        out.push(format!(
            "fills the placeholders {filled:?}, and its contract names {named:?}"
        ));
    }
    out
}

fn walk<'n>(node: &'n Node, f: &mut dyn FnMut(&'n Node)) {
    f(node);
    for c in &node.children {
        if let Child::Node(n) = c {
            walk(n, f);
        }
    }
}

/// The direction a design lays its content out in: the first layout container with more
/// than one element in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Horizontal,
    Vertical,
    Grid,
    /// No container lays out more than one element: the design places its elements itself.
    Free,
}

impl Direction {
    pub const ALL: &'static [Direction] = &[
        Direction::Horizontal,
        Direction::Vertical,
        Direction::Grid,
        Direction::Free,
    ];
}

/// The values that set a design apart (`docs/design/component-model.md`, `facets`): the
/// optional roles it draws, its picture roles and its most counts from its record, and its
/// direction and ornaments from the tree it draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Facets {
    pub renders: Vec<String>,
    pub pictures: Vec<String>,
    /// The most items of each list role, lowered where the design limits it.
    pub max: BTreeMap<String, u32>,
    pub direction: Direction,
    /// The shapes the design draws that hold no content: rules, fields, marks.
    pub ornaments: u32,
}

/// Whether an element holds content: text, a picture, a chart or a table.
fn holds_content(node: &Node) -> bool {
    node.children.iter().any(|c| match c {
        Child::Text(t) => !t.trim().is_empty(),
        Child::Node(n) => holds_content(n),
    }) || matches!(
        node.component.as_str(),
        "Picture" | "Chart" | "GraphicFrame" | "Table"
    ) || node.props.contains_key("src")
}

/// The facets of `design` of `contract`, `drawn` the tree it drew for its full sample.
pub fn facets(contract: &ComponentContract, design: &DesignMeta, drawn: &Node) -> Facets {
    let roles: Vec<SampleRole> = contract.roles.iter().map(SampleRole::of_meta).collect();
    let limits: Vec<(String, u32)> = design
        .limits
        .iter()
        .map(|(role, most)| (role.to_string(), *most))
        .collect();
    let renders = design.renders.iter().map(|r| r.to_string()).collect();
    facets_of(&roles, renders, &limits, drawn)
}

impl Subject {
    /// The facets of the subject's design, `drawn` the tree it drew for its full sample: those
    /// of a design of the deck as those of the library's.
    pub fn facets(&self, drawn: &Node) -> Facets {
        facets_of(&self.roles, self.renders.clone(), &self.limits, drawn)
    }
}

/// The facets of a design of a contract with `roles` that draws the optional ones `renders` and
/// lowers their most counts to `limits`, `drawn` the tree it drew.
fn facets_of(
    roles: &[SampleRole],
    renders: Vec<String>,
    limits: &[(String, u32)],
    drawn: &Node,
) -> Facets {
    let max = roles
        .iter()
        .filter(|r| r.kind == RoleKind::List)
        .filter_map(|r| {
            let lowered = limits.iter().find(|(p, _)| *p == r.name).map(|(_, n)| *n);
            lowered.or(r.max).map(|n| (r.name.clone(), n))
        })
        .collect();
    let mut direction = Direction::Free;
    let mut found = false;
    let mut ornaments = 0;
    walk(drawn, &mut |n| {
        let elements = n
            .children
            .iter()
            .filter(|c| matches!(c, Child::Node(_)))
            .count();
        if !found && n.component == BOX && elements > 1 {
            found = true;
            direction = match (n.props.get("display"), n.props.get("flexDirection")) {
                (Some(Prop::String(d)), _) if d == "grid" => Direction::Grid,
                (_, Some(Prop::String(f))) if f.starts_with("column") => Direction::Vertical,
                _ => Direction::Horizontal,
            };
        }
        if matches!(n.component.as_str(), "Shape" | "Connector") && !holds_content(n) {
            ornaments += 1;
        }
    });
    Facets {
        renders,
        pictures: roles
            .iter()
            .filter(|r| r.kind == RoleKind::Picture)
            .map(|r| r.name.clone())
            .collect(),
        max,
        direction,
        ornaments,
    }
}
