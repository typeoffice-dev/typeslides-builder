//! R12 (`docs/design/import-restructuring.md`): the prop values a deck repeats, written once
//! as named constants of `styles.ts` and spread where they are used (`<R {...styles.body}>`).
//! A spread evaluates to the props it replaces, so the deck builds the same; the deck-wide
//! verdict builds the printed deck to confirm it.
//!
//! A style is what of an element's props one kind of formatting holds: a run's (its run
//! properties), a paragraph's, or a shape's look (its fill, line, geometry, effects and text
//! body properties, the box left out), or one schema prop that is an object, which a
//! constant of its own holds (`rPr`, `bodyPr`, a math run's `aRPr`).

use std::collections::BTreeMap;

use typecore_registry::{Child, Node, Prop};
use typeslides_registry::placeholders::is_placeholder_component;
use typeslides_registry::restructure::{Rewrite, SPREAD, reference, referenced};

use super::report::ImportReport;

type Props = BTreeMap<String, Prop>;

/// The kinds of formatting a style holds, and the props of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Run,
    Paragraph,
    Look,
    /// One schema prop that is an object, of any element.
    Residue,
}

const RUN: &[&str] = &[
    "bold",
    "italic",
    "size",
    "color",
    "font",
    "lang",
    "underline",
    "strike",
    "highlight",
];
const PARAGRAPH: &[&str] = &[
    "align",
    "indent",
    "marginLeft",
    "lineSpacing",
    "spaceBefore",
    "spaceAfter",
    "bullet",
];
const LOOK: &[&str] = &["fill", "line", "geometry", "effects", "body", "listStyle"];

fn kind(component: &str) -> Option<(Kind, &'static [&'static str])> {
    Some(match component {
        "R" | "Field" => (Kind::Run, RUN),
        "P" => (Kind::Paragraph, PARAGRAPH),
        "Shape" | "Picture" | "Connector" | "TextBox" => (Kind::Look, LOOK),
        name if is_placeholder_component(name) => (Kind::Look, LOOK),
        _ => return None,
    })
}

/// The style a node holds: two props of its kind or more, or one that is an object.
fn style_of(node: &Node) -> Option<(Kind, Props)> {
    let (kind, keys) = kind(&node.component)?;
    let style: Props = node
        .props
        .iter()
        .filter(|(k, _)| keys.contains(&k.as_str()))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let worth = style.len() >= 2 || style.values().any(|v| matches!(v, Prop::Object(_)));
    worth.then_some((kind, style))
}

/// The props that place an element, which no style holds: an element's box is its own.
const BOX: &[&str] = &["frame"];

/// What of a node's props a constant may hold: its style, and each of its schema props
/// that is an object (`rPr`, `endParaRPr`, a math run's `aRPr`, a slide's `clrMapOvr`), one
/// constant each. When `whole` says the node's style is not shared as one, each object of
/// the style stands on its own too, so a fill the deck repeats is shared though the shapes'
/// other style props differ.
fn units(node: &Node, whole: &dyn Fn(Kind, &Props) -> bool) -> Vec<(Kind, Props)> {
    let style = style_of(node).filter(|(kind, s)| whole(*kind, s));
    let styled = |k: &str| style.as_ref().is_some_and(|(_, s)| s.contains_key(k));
    let mut out: Vec<(Kind, Props)> = node
        .props
        .iter()
        .filter(|(k, v)| {
            matches!(v, Prop::Object(_))
                && !styled(k)
                && !BOX.contains(&k.as_str())
                && k.as_str() != SPREAD
        })
        .map(|(k, v)| (Kind::Residue, Props::from([(k.clone(), v.clone())])))
        .collect();
    out.splice(0..0, style);
    out
}

/// The styles `root` repeats at least `repeat` times, as constants each node that holds one
/// spreads: the tree with the spreads in place, and the constants by name.
pub(super) fn share(
    root: &Node,
    repeat: usize,
    report: &mut ImportReport,
) -> (Node, BTreeMap<String, Props>) {
    // Every style in document order, with how often it occurs; then every object of a node
    // whose style is not repeated enough to be shared whole, on its own.
    let mut order: Vec<(Kind, Props)> = Vec::new();
    let mut counts: BTreeMap<(Kind, String), usize> = BTreeMap::new();
    visit(root, &mut |node| {
        if let Some((kind, style)) = style_of(node) {
            let n = counts.entry((kind, format!("{style:?}"))).or_default();
            if *n == 0 {
                order.push((kind, style));
            }
            *n += 1;
        }
    });
    let styles = counts.clone();
    let whole = |kind: Kind, style: &Props| {
        styles
            .get(&(kind, format!("{style:?}")))
            .is_some_and(|n| *n >= repeat)
    };
    visit(root, &mut |node| {
        for (kind, style) in units(node, &whole) {
            if kind != Kind::Residue {
                continue;
            }
            let n = counts.entry((kind, format!("{style:?}"))).or_default();
            if *n == 0 {
                order.push((kind, style));
            }
            *n += 1;
        }
    });
    let count = |kind: Kind, style: &Props| counts[&(kind, format!("{style:?}"))];
    let shared: Vec<(Kind, Props)> = order
        .into_iter()
        .filter(|(k, s)| count(*k, s) >= repeat)
        .collect();
    let names = names(&shared, &count);
    let mut by_style: BTreeMap<(Kind, String), String> = BTreeMap::new();
    let mut constants = BTreeMap::new();
    for ((kind, style), name) in shared.iter().zip(&names) {
        by_style.insert((*kind, format!("{style:?}")), name.clone());
        constants.insert(name.clone(), style.clone());
    }
    let mut out = root.clone();
    let mut applied = 0;
    visit_mut(&mut out, &mut |node| {
        let mut spread = Vec::new();
        for (kind, style) in units(node, &whole) {
            let Some(name) = by_style.get(&(kind, format!("{style:?}"))) else {
                continue;
            };
            for k in style.keys() {
                node.props.remove(k);
            }
            spread.push(Prop::String(name.clone()));
            applied += 1;
        }
        if !spread.is_empty() {
            node.props.insert(SPREAD.into(), Prop::List(spread));
        }
    });
    report.count(Rewrite::SharedStyles).applied += applied;
    (out, constants)
}

/// The words JavaScript reserves, which no constant is named.
const RESERVED: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "let",
    "static",
    "implements",
    "interface",
    "package",
    "private",
    "protected",
    "public",
    "await",
];

/// The shortest printed object R12 shares inside a prop value: a smaller one costs about
/// as many bytes as the reference that would stand for it.
const INNER_MIN: usize = 40;

/// R12 inside prop values: an object inside a node's prop value (a table cell's border, a
/// chart's text formatting) that the deck repeats at least `repeat` times becomes a constant
/// of its own, and each copy a reference to it (`styles.<name>`), which evaluates to the
/// same object. The largest repeated object is taken first; one inside it is not taken
/// again. Boxes stay where they are, as [`units`] leaves them.
pub(super) fn share_inner(
    root: &Node,
    repeat: usize,
    constants: &mut BTreeMap<String, Props>,
    report: &mut ImportReport,
) -> Node {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    visit(root, &mut |node| {
        for (k, v) in &node.props {
            if k != SPREAD && !BOX.contains(&k.as_str()) {
                count_inner(v, &mut counts);
            }
        }
    });
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut out = root.clone();
    let mut applied = 0;
    visit_mut(&mut out, &mut |node| {
        for (k, v) in node.props.iter_mut() {
            if k != SPREAD && !BOX.contains(&k.as_str()) {
                applied += replace_inner(k, v, repeat, &counts, &mut names, constants);
            }
        }
    });
    report.count(Rewrite::SharedStyles).applied += applied;
    out
}

/// Whether R12 may share `value` inside a prop value: an object of two entries or more that
/// prints longer than [`INNER_MIN`] and stands for no constant already.
fn inner_candidate(value: &Prop) -> Option<String> {
    let Prop::Object(o) = value else { return None };
    if o.len() < 2 || referenced(value).is_some() {
        return None;
    }
    let text = format!("{value:?}");
    (text.len() >= INNER_MIN).then_some(text)
}

fn count_inner(value: &Prop, counts: &mut BTreeMap<String, usize>) {
    if let Some(text) = inner_candidate(value) {
        *counts.entry(text).or_default() += 1;
    }
    match value {
        Prop::Object(o) => o.values().for_each(|v| count_inner(v, counts)),
        Prop::List(items) => items.iter().for_each(|v| count_inner(v, counts)),
        _ => {}
    }
}

/// Replaces the repeated objects in `value` (under the key `key`) with references, the
/// largest first; returns how many it replaced.
fn replace_inner(
    key: &str,
    value: &mut Prop,
    repeat: usize,
    counts: &BTreeMap<String, usize>,
    names: &mut BTreeMap<String, String>,
    constants: &mut BTreeMap<String, Props>,
) -> usize {
    if let Some(text) = inner_candidate(value)
        && counts.get(&text).is_some_and(|n| *n >= repeat)
        && let Prop::Object(o) = value
    {
        let name = match names.get(&text) {
            Some(name) => name.clone(),
            None => {
                let base = if is_identifier(key) && !RESERVED.contains(&key) {
                    key
                } else {
                    "part"
                };
                let mut name = base.to_string();
                let mut n = 2;
                while constants.contains_key(&name) {
                    name = format!("{base}_{n}");
                    n += 1;
                }
                constants.insert(name.clone(), o.clone());
                names.insert(text, name.clone());
                name
            }
        };
        *value = reference(&name);
        return 1;
    }
    match value {
        Prop::Object(o) => o
            .iter_mut()
            .map(|(k, v)| replace_inner(k, v, repeat, counts, names, constants))
            .sum(),
        Prop::List(items) => items
            .iter_mut()
            .map(|v| replace_inner(key, v, repeat, counts, names, constants))
            .sum(),
        _ => 0,
    }
}

/// The constants' names (`docs/design/import-restructuring.md`, R12): a run style's text
/// role by its size among the deck's run styles (`body` the most used, `heading` the most
/// used larger one, `caption` the most used smaller one); else the theme slot of its color
/// or fill when R11a wrote one (`accent1`, then `accent1_2`); else `style1..n` in the order
/// first used. A name already taken gains the next number.
fn names(shared: &[(Kind, Props)], count: &dyn Fn(Kind, &Props) -> usize) -> Vec<String> {
    let size = |s: &Props| match s.get("size") {
        Some(Prop::String(v)) => v.strip_suffix("pt").and_then(|n| n.parse::<f64>().ok()),
        _ => None,
    };
    let most = |filter: &dyn Fn(f64) -> bool| -> Option<usize> {
        shared
            .iter()
            .enumerate()
            .filter(|(_, (k, s))| *k == Kind::Run && size(s).is_some_and(filter))
            .max_by(|(i, (k, a)), (j, (_, b))| count(*k, a).cmp(&count(*k, b)).then(j.cmp(i)))
            .map(|(i, _)| i)
    };
    let mut roles: BTreeMap<usize, &str> = BTreeMap::new();
    if let Some(body) = most(&|_| true) {
        roles.insert(body, "body");
        if let Some(b) = size(&shared[body].1) {
            if let Some(h) = most(&|s| s > b) {
                roles.insert(h, "heading");
            }
            if let Some(c) = most(&|s| s < b) {
                roles.insert(c, "caption");
            }
        }
    }
    let mut taken: Vec<String> = Vec::new();
    let mut next = 1;
    shared
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let slot = slot(&shared[i].1).map(|slot| {
                let mut name = slot.clone();
                let mut n = 2;
                while taken.contains(&name) || roles.values().any(|r| *r == name) {
                    name = format!("{slot}_{n}");
                    n += 1;
                }
                name
            });
            let name = match (roles.get(&i), slot) {
                (Some(role), _) => (*role).to_string(),
                (None, Some(slot)) => slot,
                (None, None) => loop {
                    let candidate = format!("style{next}");
                    next += 1;
                    if !taken.contains(&candidate) {
                        break candidate;
                    }
                },
            };
            taken.push(name.clone());
            name
        })
        .collect()
}

/// The theme slot a style's color or fill names (`{ scheme: "accent1" }`), the main color
/// slot of the style.
fn slot(style: &Props) -> Option<String> {
    ["color", "fill"].iter().find_map(|k| match style.get(*k) {
        Some(Prop::Object(o)) => match o.get("scheme") {
            Some(Prop::String(s)) if is_identifier(s) => Some(s.clone()),
            _ => None,
        },
        _ => None,
    })
}

fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric())
}

fn visit(node: &Node, f: &mut dyn FnMut(&Node)) {
    f(node);
    for child in &node.children {
        if let Child::Node(n) = child {
            visit(n, f);
        }
    }
}

fn visit_mut(node: &mut Node, f: &mut dyn FnMut(&mut Node)) {
    f(node);
    for child in &mut node.children {
        if let Child::Node(n) = child {
            visit_mut(n, f);
        }
    }
}

/// The constants a tree's nodes spread, out of `constants`.
pub(super) fn used(root: &Node, constants: &BTreeMap<String, Props>) -> BTreeMap<String, Props> {
    let mut out = BTreeMap::new();
    visit(root, &mut |node| {
        if let Some(Prop::List(names)) = node.props.get(SPREAD) {
            for name in names {
                if let Prop::String(name) = name
                    && let Some(style) = constants.get(name)
                {
                    out.insert(name.clone(), style.clone());
                }
            }
        }
        for (k, v) in &node.props {
            if k != SPREAD {
                references_in(v, constants, &mut out);
            }
        }
    });
    out
}

/// The constants the references in `value` stand for, out of `constants`.
fn references_in(
    value: &Prop,
    constants: &BTreeMap<String, Props>,
    out: &mut BTreeMap<String, Props>,
) {
    if let Some(name) = referenced(value) {
        if let Some(c) = constants.get(name) {
            out.insert(name.to_string(), c.clone());
        }
        return;
    }
    match value {
        Prop::Object(o) => o.values().for_each(|v| references_in(v, constants, out)),
        Prop::List(items) => items.iter().for_each(|v| references_in(v, constants, out)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_registry::object;

    fn run(size: &str, color: Option<&str>) -> Node {
        let mut r = Node::new("R")
            .prop("size", size.into())
            .prop("bold", Prop::Bool(true));
        if let Some(slot) = color {
            r = r.prop("color", object([("scheme", slot.into())]));
        }
        r
    }

    /// A schema prop that is an object and repeats becomes a constant of its own beside the
    /// node's style; a box never does, and a value used fewer times stays where it is.
    #[test]
    fn a_repeated_schema_object_is_shared_beside_the_style() {
        let math = object([("i", Prop::Bool(true)), ("sz", "24pt".into())]);
        let frame = object([("x", "1pt".into())]);
        let mut slide = Node::new("Slide");
        for _ in 0..3 {
            slide.children.push(Child::from(
                Node::new("M_R")
                    .prop("aRPr", math.clone())
                    .prop("frame", frame.clone()),
            ));
        }
        slide.children.push(Child::from(
            Node::new("M_R").prop("aRPr", object([("b", Prop::Bool(true))])),
        ));
        let mut report = ImportReport::default();
        let (out, constants) = share(&slide, 3, &mut report);
        assert_eq!(constants.len(), 1, "{constants:?}");
        let (name, style) = constants.iter().next().expect("one constant");
        assert_eq!(style.get("aRPr"), Some(&math));
        let nodes: Vec<&Node> = out
            .children
            .iter()
            .filter_map(|c| match c {
                Child::Node(n) => Some(&**n),
                Child::Text(_) => None,
            })
            .collect();
        for n in &nodes[..3] {
            assert_eq!(
                n.props.get(SPREAD),
                Some(&Prop::List(vec![Prop::String(name.clone())]))
            );
            assert!(!n.props.contains_key("aRPr"));
            assert_eq!(n.props.get("frame"), Some(&frame));
        }
        assert!(nodes[3].props.contains_key("aRPr"));
    }

    /// A fill two shapes repeat is shared on its own when the rest of their look differs.
    #[test]
    fn an_object_of_a_style_not_shared_whole_is_shared_on_its_own() {
        let fill = object([("scheme", "accent1".into())]);
        let mut slide = Node::new("Slide");
        for geometry in ["rect", "ellipse"] {
            slide.children.push(Child::from(
                Node::new("Shape")
                    .prop("fill", fill.clone())
                    .prop("geometry", geometry.into()),
            ));
        }
        let mut report = ImportReport::default();
        let (out, constants) = share(&slide, 2, &mut report);
        assert_eq!(constants.len(), 1, "{constants:?}");
        for child in &out.children {
            let Child::Node(n) = child else { continue };
            assert!(n.props.contains_key(SPREAD) && !n.props.contains_key("fill"));
            assert!(n.props.contains_key("geometry"));
        }
    }

    /// A border every table cell repeats becomes one constant, each copy a reference to it,
    /// inside cell properties that differ; a box stays where it is.
    #[test]
    fn a_repeated_object_inside_a_prop_value_is_shared() {
        let border = object([
            ("w", "1pt".into()),
            ("cap", "flat".into()),
            (
                "solidFill",
                object([("srgbClr", object([("val", "000000".into())]))]),
            ),
        ]);
        let cell = |text: &str| {
            object([(
                "tcPr",
                object([
                    ("anchor", text.into()),
                    ("lnL", border.clone()),
                    ("lnR", border.clone()),
                ]),
            )])
        };
        let frame = object([("x", "1pt".into()), ("y", "2pt".into())]);
        let mut slide = Node::new("Slide");
        slide.children.push(Child::from(
            Node::new("GraphicFrame")
                .prop("cells", Prop::List(vec![cell("a"), cell("b")]))
                .prop("frame", frame.clone()),
        ));
        let mut report = ImportReport::default();
        let mut constants = BTreeMap::new();
        let out = share_inner(&slide, 2, &mut constants, &mut report);
        let Prop::Object(expected) = border.clone() else {
            unreachable!()
        };
        assert_eq!(constants.get("lnL"), Some(&expected), "{constants:?}");
        assert_eq!(constants.len(), 1);
        let Child::Node(frame_node) = &out.children[0] else {
            unreachable!()
        };
        let Some(Prop::List(cells)) = frame_node.props.get("cells") else {
            panic!()
        };
        for c in cells {
            let Prop::Object(c) = c else { panic!() };
            let Some(Prop::Object(tc)) = c.get("tcPr") else {
                panic!()
            };
            assert_eq!(tc.get("lnL"), Some(&reference("lnL")));
            assert_eq!(tc.get("lnR"), Some(&reference("lnL")));
        }
        assert_eq!(frame_node.props.get("frame"), Some(&frame));
        assert_eq!(used(&out, &constants).len(), 1);
    }

    /// The text roles name run styles by size, a theme slot names a style R11a wrote with
    /// one, and the rest are numbered in the order first used.
    #[test]
    fn constants_take_a_role_a_theme_slot_or_a_number() {
        let mut slide = Node::new("Slide");
        let shape = |runs: Vec<Node>| {
            let mut p = Node::new("P");
            p.children = runs.into_iter().map(Child::from).collect();
            Child::from(p)
        };
        let mut runs = Vec::new();
        for _ in 0..4 {
            runs.push(run("18pt", None));
        }
        for _ in 0..3 {
            runs.push(run("32pt", None));
            runs.push(run("12pt", None));
        }
        for _ in 0..3 {
            runs.push(run("18pt", Some("accent1")));
        }
        for _ in 0..3 {
            runs.push(run("24pt", Some("accent1")).prop("italic", Prop::Bool(true)));
        }
        let mut look = Vec::new();
        for _ in 0..3 {
            look.push(Child::from(
                Node::new("Shape")
                    .prop("geometry", "ellipse".into())
                    .prop("line", "none".into()),
            ));
        }
        slide.children.push(shape(runs));
        slide.children.extend(look);
        let mut report = ImportReport::default();
        let (_, constants) = share(&slide, 3, &mut report);
        let names: Vec<&str> = constants.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            [
                "accent1",
                "accent1_2",
                "body",
                "caption",
                "heading",
                "style1"
            ]
        );
        assert_eq!(
            constants["body"].get("size"),
            Some(&Prop::String("18pt".into()))
        );
        assert_eq!(
            constants["style1"].get("geometry"),
            Some(&Prop::String("ellipse".into()))
        );
    }
}
