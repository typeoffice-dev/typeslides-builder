//! The element difference between two builds with where each value of the second came from,
//! and the source edits that put back what one build had (`docs/design/deck-inputs.md`,
//! 「두 빌드의 요소 차이」).
//!
//! A field of an element is a value of the XML the build wrote (`spPr/xfrm/off@x`); where it
//! came from is the prop leaf or text of the element's node, or of a node under it, whose value
//! writes it: the same text, a length in its unit for EMU, a size in points for hundredths of a
//! point, a `#RRGGBB` color, a percentage, a truth value. When several leaves write the value,
//! the one whose name the field's name suggests is taken (`x` for `off@x`, `width` for
//! `ext@cx`); when that leaves none or several, the value is told computed. The leaf found is
//! then told by [`value_source`](typecore_lang::value_source): a literal (with its provenance key and
//! how many places use it), a data read, a variant's value or a computed value.

use crate::ast::SLIDES_LANG;
use schemars::JsonSchema;
use serde::Serialize;
use typecore_author::{element_at, offset, position, provenance_key};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::{Difference, ValueOrigin};
use typecore_registry::{Child, Node, Prop, Source};
use typecore_units::authored::{emu_per, length_emu};
use typecore_units::js;
use typeslides_author::{data_of, index};
use typeslides_doc::{DeckDiff, DeckModel, ElementName, deck_diff, layout_placed};

use typecore_lang::QueryError;
use typecore_lang::ast::ops::reader;
use typecore_lang::ast::{AstEdit, Target, node_at, text as source_text};
use typecore_lang::{Chip, value_source};

/// A build with what it was built from: its files and the tree it evaluated to.
#[derive(Clone, Copy)]
pub struct BuildSources<'a> {
    pub files: &'a Files,
    pub built: &'a Built,
    pub tree: &'a Node,
}

/// [`deck_diff`] from `before` to `after`, each changed field with where `after`'s value came
/// from.
pub fn deck_diff_of(before: &Built, after: &BuildSources<'_>) -> DeckDiff {
    let mut diff = deck_diff(before, after.built);
    let after_model = DeckModel::of(after.built);
    for slide in &mut diff.slides {
        let Some(index) = after_model
            .deck
            .slides
            .iter()
            .position(|s| s.key == slide.slide)
        else {
            continue;
        };
        let placed = layout_placed(after.built, index);
        for element in &mut slide.changed {
            let laid = placed.contains(&element.after.location);
            for field in &mut element.fields {
                field.origin = Some(origin(after, &element.after, laid, &field.difference));
            }
        }
        let slide_node = slide_node(after, index);
        for field in &mut slide.fields {
            field.origin = Some(match slide_node {
                Some(node) => origin_in(after, node, false, false, &field.difference),
                None => ValueOrigin::Unsupported,
            });
        }
    }
    diff
}

/// The `Slide` node of the slide at `index`.
fn slide_node<'t>(src: &BuildSources<'t>, index: usize) -> Option<&'t Node> {
    let path = src
        .built
        .sites
        .units
        .get(index)?
        .element
        .as_ref()?
        .path
        .to_string();
    node_at(src.tree, &path)
}

/// Where the value of `field` of the element `name` came from in `src`; `laid` when the layout
/// places the element.
fn origin(
    src: &BuildSources<'_>,
    name: &ElementName,
    laid: bool,
    field: &Difference,
) -> ValueOrigin {
    match name.element.as_deref().and_then(|e| node_at(src.tree, e)) {
        Some(node) => origin_in(src, node, true, laid, field),
        None => ValueOrigin::Unsupported,
    }
}

fn origin_in(
    src: &BuildSources<'_>,
    node: &Node,
    deep: bool,
    laid: bool,
    field: &Difference,
) -> ValueOrigin {
    match locate(src, node, deep, laid, field) {
        Located::Literal(l) => ValueOrigin::Literal {
            written: l.written,
            key: l.key,
            uses: l.uses,
        },
        Located::Other(origin) => origin,
    }
}

/// How the leaf a field's value came from writes it.
#[derive(Debug, Clone, PartialEq)]
enum Written {
    /// A string or a JSX text that is the value.
    Text,
    /// A number whose text is the value.
    Number,
    /// A length in the unit, for a value in EMU.
    Length(String),
    /// A size in points (`20pt`), for hundredths of a point.
    Points,
    /// A `#RRGGBB` color, for `RRGGBB`.
    Hex,
    /// A percentage (`50%`), for thousandths of a percent.
    Percent,
    /// A truth value, for `1`, `0`, `true` or `false`.
    Flag,
    /// A number, for the number times the factor (points for hundredths, degrees for
    /// 60000ths).
    Scaled(f64),
}

/// The factors a number leaf may be written at.
const FACTORS: [f64; 2] = [100.0, 60_000.0];

/// A leaf of a node: a prop value at a path, or a text child.
struct Leaf<'n> {
    node: &'n Node,
    path: Vec<String>,
    value: LeafValue<'n>,
}

enum LeafValue<'n> {
    Prop(&'n Prop),
    Text(&'n str),
}

/// Every leaf of `node` and, with `deep`, of the nodes under it but for the members of a
/// group, which are elements of their own.
fn leaves<'n>(node: &'n Node, deep: bool, out: &mut Vec<Leaf<'n>>) {
    fn props<'n>(node: &'n Node, path: &mut Vec<String>, value: &'n Prop, out: &mut Vec<Leaf<'n>>) {
        match value {
            Prop::Object(o) => {
                for (k, v) in o {
                    path.push(k.clone());
                    props(node, path, v, out);
                    path.pop();
                }
            }
            Prop::List(items) => {
                for (i, v) in items.iter().enumerate() {
                    path.push(i.to_string());
                    props(node, path, v, out);
                    path.pop();
                }
            }
            leaf => out.push(Leaf {
                node,
                path: path.clone(),
                value: LeafValue::Prop(leaf),
            }),
        }
    }
    for (name, value) in &node.props {
        props(node, &mut vec![name.clone()], value, out);
    }
    for (i, child) in node.children.iter().enumerate() {
        match child {
            Child::Text(t) => out.push(Leaf {
                node,
                path: vec!["children".into(), i.to_string()],
                value: LeafValue::Text(t),
            }),
            Child::Node(n) if deep && node.component != "Group" => leaves(n, true, out),
            Child::Node(_) => {}
        }
    }
}

/// The leaf names a field's attribute suggests, by the attribute.
const HINTS: &[(&str, &[&str])] = &[
    ("x", &["x"]),
    ("y", &["y"]),
    ("cx", &["width", "cx"]),
    ("cy", &["height", "cy"]),
    ("sz", &["size", "sz"]),
    ("b", &["bold", "b"]),
    ("i", &["italic", "i"]),
    ("u", &["underline", "u"]),
    ("algn", &["align", "algn"]),
    ("rot", &["rotation", "rot"]),
    ("descr", &["descr", "alt"]),
    ("name", &["name"]),
];

/// How `leaf` writes `value` for a field, if it does; `text` for a field that is an element's
/// text.
fn written(leaf: &LeafValue<'_>, text: bool, value: &str) -> Option<Written> {
    let number = || value.trim().parse::<f64>().ok();
    match leaf {
        LeafValue::Text(t) => (*t == value).then_some(Written::Text),
        LeafValue::Prop(Prop::String(s)) => {
            if s == value {
                return Some(Written::Text);
            }
            if text {
                return None;
            }
            if s.strip_prefix('#')
                .is_some_and(|hex| hex.eq_ignore_ascii_case(value))
            {
                return Some(Written::Hex);
            }
            let v = number()?;
            if let Some(emu) = length_emu(s)
                && emu.round() == v
            {
                let unit = s
                    .trim()
                    .trim_start_matches(|c: char| !c.is_ascii_alphabetic());
                return Some(Written::Length(unit.to_string()));
            }
            if let Some(pt) = s
                .strip_suffix("pt")
                .and_then(|n| n.trim().parse::<f64>().ok())
                && (pt * 100.0).round() == v
            {
                return Some(Written::Points);
            }
            if let Some(p) = s
                .strip_suffix('%')
                .and_then(|n| n.trim().parse::<f64>().ok())
                && (p * 1000.0).round() == v
            {
                return Some(Written::Percent);
            }
            None
        }
        LeafValue::Prop(Prop::Number(n)) => {
            if js::number(*n) == value || number() == Some(*n) {
                return Some(Written::Number);
            }
            if text {
                return None;
            }
            let v = number()?;
            FACTORS
                .iter()
                .find(|f| (n * *f).round() == v)
                .map(|f| Written::Scaled(*f))
        }
        LeafValue::Prop(Prop::Bool(b)) if !text => match value {
            "1" | "true" if *b => Some(Written::Flag),
            "0" | "false" if !*b => Some(Written::Flag),
            _ => None,
        },
        _ => None,
    }
}

/// The literal a field's value was written as, found.
struct Literal {
    written: Source,
    key: Option<String>,
    uses: usize,
    how: Written,
}

enum Located {
    Literal(Literal),
    Other(ValueOrigin),
}

/// The leaf of `node` the value of `field` came from: among the nodes under it too for an
/// element's node (`deep`), among its own props and text for a slide's.
fn locate(
    src: &BuildSources<'_>,
    node: &Node,
    deep: bool,
    laid: bool,
    field: &Difference,
) -> Located {
    let path = field.path.0.as_str();
    if laid && path.starts_with("spPr/xfrm") {
        return Located::Other(ValueOrigin::LayoutPlaced);
    }
    let text = path.ends_with("#text");
    let attribute = path.rsplit_once('@').map(|(_, a)| a);
    let mut all = Vec::new();
    leaves(node, deep, &mut all);
    let found: Vec<(&Leaf<'_>, Written)> = all
        .iter()
        .filter_map(|l| Some((l, written(&l.value, text, &field.right)?)))
        .collect();
    let chosen = match found.as_slice() {
        [one] => Some(one),
        [] => None,
        many => {
            let hinted: Vec<_> = attribute
                .and_then(|a| HINTS.iter().find(|(h, _)| *h == a))
                .map(|(_, names)| {
                    many.iter()
                        .filter(|(l, _)| {
                            l.path
                                .iter()
                                .rev()
                                .find(|s| s.parse::<usize>().is_err())
                                .is_some_and(|s| names.contains(&s.as_str()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            match hinted.as_slice() {
                [one] => Some(*one),
                _ => return Located::Other(ValueOrigin::Computed),
            }
        }
    };
    let Some((leaf, how)) = chosen else {
        return Located::Other(ValueOrigin::Unsupported);
    };
    let Ok(source) = value_source(
        &SLIDES_LANG,
        src.files,
        src.tree,
        &leaf.node.path.to_string(),
        &leaf.path,
    ) else {
        return Located::Other(ValueOrigin::Computed);
    };
    if let Some(v) = source.variant {
        return Located::Other(ValueOrigin::Variant {
            file: v.file,
            key: v.key,
        });
    }
    let uses = match source.chip {
        Chip::Shared { uses } => uses,
        Chip::Set | Chip::ThisOnly | Chip::ListItem => 1,
        Chip::Default => return Located::Other(ValueOrigin::Unsupported),
        Chip::Computed { .. } => return Located::Other(ValueOrigin::Computed),
        Chip::Automatic => {
            let read = reader(src.files);
            return Located::Other(
                match data_of(leaf.node, &leaf.path.join("."), &read)
                    .ok()
                    .flatten()
                    .and_then(|d| {
                        let text = read(&d.file)?;
                        let (line, column) = position(text, d.call.start);
                        let (end_line, end_column) = position(text, d.call.end);
                        Some(Source {
                            file: d.file,
                            line,
                            column,
                            end_line,
                            end_column,
                        })
                    }) {
                    Some(written) => ValueOrigin::Data { written },
                    None => ValueOrigin::Computed,
                },
            );
        }
    };
    let Some(written) = source.written else {
        return Located::Other(ValueOrigin::Computed);
    };
    Located::Literal(Literal {
        key: key_of(src.files, &written),
        written,
        uses,
        how: how.clone(),
    })
}

/// The provenance key of the literal written at `at`.
pub(crate) fn key_of(files: &Files, at: &Source) -> Option<String> {
    let text = std::str::from_utf8(files.get(&at.file)?).ok()?;
    let start = offset(text, at.line, at.column)?;
    let end = offset(text, at.end_line, at.end_column)?;
    let structure = index(&at.file, text).ok()?;
    provenance_key(&at.file, &structure, start..end).map(|k| k.to_string())
}

/// `value`, a field's value of another build, as the TSX expression the literal that wrote
/// this build's value writes it in.
fn rewritten(how: &Written, value: &str) -> Option<String> {
    let number = || value.trim().parse::<f64>().ok();
    let string = |s: String| serde_json::Value::String(s).to_string();
    Some(match how {
        Written::Text => string(value.to_string()),
        Written::Number => js::number(number()?),
        Written::Length(unit) => {
            let n = number()? / emu_per(unit)?;
            string(format!("{}{unit}", js::rounded(n)))
        }
        Written::Points => string(format!("{}pt", js::number(number()? / 100.0))),
        Written::Hex => string(format!("#{}", value.to_ascii_uppercase())),
        Written::Percent => string(format!("{}%", js::number(number()? / 1000.0))),
        Written::Flag => match value {
            "1" | "true" => "true".into(),
            "0" | "false" => "false".into(),
            _ => return None,
        },
        Written::Scaled(f) => js::number(number()? / f),
    })
}

/// The edit that writes `value` (a field's value of another build) where this build's value
/// of the field was written, or why there is none.
pub(crate) fn field_edit(
    src: &BuildSources<'_>,
    name: &ElementName,
    laid: bool,
    field: &Difference,
    value: &str,
) -> Result<AstEdit, ValueOrigin> {
    let node = name
        .element
        .as_deref()
        .and_then(|e| node_at(src.tree, e))
        .ok_or(ValueOrigin::Unsupported)?;
    // A slide's own fields are its own props'; an element's are its node's and those under it.
    let deep = node.component != "Slide";
    match locate(src, node, deep, laid, field) {
        Located::Literal(l) => {
            let value = rewritten(&l.how, value).ok_or(ValueOrigin::Computed)?;
            Ok(AstEdit::SetLiteral {
                file: l.written.file,
                line: l.written.line,
                column: l.written.column,
                end_line: l.written.end_line,
                end_column: l.written.end_column,
                value,
            })
        }
        Located::Other(origin) => Err(origin),
    }
}

/// What a field of an element left as it is, and why.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct FieldKept {
    #[serde(flatten)]
    pub field: Difference,
    /// Where this build's value came from: anything but a literal.
    pub reason: ValueOrigin,
}

/// The edits that put back an element's values as another build had them.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Restore {
    /// The element, by its element path in the evaluated tree.
    pub element: String,
    /// Each a literal the value was written as, given the other build's value.
    pub edits: Vec<AstEdit>,
    /// The fields no literal wrote: computed, data, layout placed, preserved, unsupported.
    pub kept: Vec<FieldKept>,
}

/// The edits that give the element at `element` of `now` (its element path in `now`'s tree)
/// every value `then` had for it: for each field that differs, the literal `now`'s value was
/// written as takes `then`'s value, written as that literal writes it. A field whose value no
/// literal wrote (a computed value, a data read, a position the layout gives) is returned
/// with its reason and no edit.
pub fn restore_edits(
    now: &BuildSources<'_>,
    then: &Built,
    element: &str,
) -> Result<Restore, QueryError> {
    let diff = deck_diff(then, now.built);
    let mut out = Restore {
        element: element.to_string(),
        edits: Vec::new(),
        kept: Vec::new(),
    };
    let mut found = false;
    let now_model = DeckModel::of(now.built);
    for slide in &diff.slides {
        let Some(index) = now_model
            .deck
            .slides
            .iter()
            .position(|s| s.key == slide.slide)
        else {
            continue;
        };
        let placed = layout_placed(now.built, index);
        for e in slide
            .changed
            .iter()
            .filter(|e| e.after.element.as_deref() == Some(element))
        {
            found = true;
            let laid = placed.contains(&e.after.location);
            for f in &e.fields {
                // The diff runs from `then` to `now`: `left` is the value to put back.
                match field_edit(now, &e.after, laid, &f.difference, &f.difference.left) {
                    Ok(edit) if !out.edits.contains(&edit) => out.edits.push(edit),
                    Ok(_) => {}
                    Err(reason) => out.kept.push(FieldKept {
                        field: f.difference.clone(),
                        reason,
                    }),
                }
            }
        }
    }
    if !found && node_at(now.tree, element).is_none() {
        return Err(QueryError::NoElement {
            element: element.to_string(),
        });
    }
    Ok(out)
}

/// The edit that puts the element at `element` of `then` (its element path in `then`'s tree),
/// which `now` does not have, back into `now`'s source: its JSX as `then` wrote it, in the
/// parent at the same path in `now`, right after the sibling written before it in `then` where
/// `now` has that sibling at the same path, else last.
pub fn revive_edit(
    now: &BuildSources<'_>,
    then: &BuildSources<'_>,
    element: &str,
) -> Result<AstEdit, QueryError> {
    let missing = || QueryError::NoElement {
        element: element.to_string(),
    };
    let node = node_at(then.tree, element).ok_or_else(missing)?;
    if node_at(now.tree, element).is_some() {
        return Err(QueryError::edit(format!("{element} is in the deck now")));
    }
    let at = node
        .source
        .as_ref()
        .ok_or_else(|| QueryError::edit(format!("{element} was written in no source")))?;
    let text = source_text(&SLIDES_LANG, then.files, &at.file)?;
    let ranges = element_at(&at.file, text, at)
        .map_err(|ds| QueryError::edit(ds.first().map(ToString::to_string).unwrap_or_default()))?
        .ok_or_else(|| QueryError::edit(format!("no element starts at {at}")))?;
    let tsx = text[ranges.range.clone()].to_string();
    let parent_path = parent_of(then.tree, element).ok_or_else(missing)?;
    let then_parent = node_at(then.tree, &parent_path).ok_or_else(missing)?;
    let parent = node_at(now.tree, &parent_path).ok_or_else(|| {
        QueryError::edit(format!(
            "{parent_path}, where {element} stood, is not in the deck now"
        ))
    })?;
    // The sibling written before it in `then`, and its place among `now`'s children.
    let before = then_parent
        .children
        .iter()
        .take_while(|c| !matches!(c, Child::Node(n) if n.path.to_string() == element))
        .filter_map(|c| match c {
            Child::Node(n) => Some(n.path.to_string()),
            Child::Text(_) => None,
        })
        .last();
    let index = before.and_then(|b| {
        parent
            .children
            .iter()
            .position(|c| matches!(c, Child::Node(n) if n.path.to_string() == b))
            .map(|i| i + 1)
    });
    Ok(AstEdit::Insert {
        target: Target::Path {
            element: parent_path,
        },
        index,
        tsx,
    })
}

/// The element path of the parent of the node at `element` in `tree`.
fn parent_of(tree: &Node, element: &str) -> Option<String> {
    fn walk(node: &Node, element: &str) -> Option<String> {
        for c in &node.children {
            if let Child::Node(n) = c {
                if n.path.to_string() == element {
                    return Some(node.path.to_string());
                }
                if let Some(found) = walk(n, element) {
                    return Some(found);
                }
            }
        }
        None
    }
    walk(tree, element)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prop(s: &str) -> Prop {
        Prop::String(s.into())
    }

    #[test]
    fn a_value_is_written_by_the_leaf_whose_conversion_gives_it_and_back() {
        let cases: [(Prop, bool, &str, Written, &str, &str); 7] = [
            (
                prop("1cm"),
                false,
                "360000",
                Written::Length("cm".into()),
                "720000",
                "\"2cm\"",
            ),
            (
                prop("20pt"),
                false,
                "2000",
                Written::Points,
                "2400",
                "\"24pt\"",
            ),
            (
                prop("#1F4E79"),
                false,
                "1f4e79",
                Written::Hex,
                "00ff00",
                "\"#00FF00\"",
            ),
            (
                prop("50%"),
                false,
                "50000",
                Written::Percent,
                "25000",
                "\"25%\"",
            ),
            (Prop::Bool(true), false, "1", Written::Flag, "0", "false"),
            (Prop::Number(12.0), true, "12", Written::Number, "25", "25"),
            (
                prop("Revenue"),
                true,
                "Revenue",
                Written::Text,
                "Costs",
                "\"Costs\"",
            ),
        ];
        for (leaf, text, value, how, other, expression) in cases {
            let got = written(&LeafValue::Prop(&leaf), text, value);
            assert_eq!(got.as_ref(), Some(&how), "{leaf:?} {value}");
            assert_eq!(
                rewritten(&how, other).as_deref(),
                Some(expression),
                "{how:?}"
            );
        }
        // A text field is no length, and a length no text.
        assert_eq!(
            written(&LeafValue::Prop(&prop("1cm")), true, "360000"),
            None
        );
        assert_eq!(written(&LeafValue::Text("1cm"), false, "360000"), None);
    }
}
