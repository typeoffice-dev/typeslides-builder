//! The text shapes: placeholders, the slide furniture, the text box and the bulleted list.

use std::collections::BTreeMap;

use super::{Call, Expanded, js, node, num, obj, text};
use crate::placeholders::{
    CENTERED_TITLE, DATE_TIME, FOOTER, PLACEHOLDER, PlaceholderComponent, SLIDE_NUMBER, SUBTITLE,
    TITLE,
};
use typecore_registry::node::{Child, Node, Prop};

/// The paragraphs of a text body: text and runs become one paragraph, paragraphs stay.
pub(super) fn paragraphs(children: &[Child]) -> Result<Vec<Child>, String> {
    if children.is_empty() {
        return Ok(Vec::new());
    }
    let is_paragraph = |c: &Child| matches!(c, Child::Node(n) if n.component == "P");
    if children.iter().all(is_paragraph) {
        return Ok(children.to_vec());
    }
    if children.iter().any(is_paragraph) {
        return Err("a shape holds either paragraphs or text and runs, not both".into());
    }
    Ok(vec![Child::from(node(
        "P",
        BTreeMap::new(),
        children.to_vec(),
    ))])
}

/// Each item and its sub-items, one level deeper per nesting.
fn items(list: &[Prop], level: u32, out: &mut Vec<(String, u32)>) -> Result<(), String> {
    for item in list {
        match item {
            Prop::String(_) | Prop::Number(_) => out.push((js::string(item), level)),
            Prop::Object(o) => {
                let Some(Prop::String(t)) = o.get("text") else {
                    return Err("an item is a string or { text, items }".into());
                };
                out.push((t.clone(), level));
                match o.get("items") {
                    Some(Prop::List(sub)) => items(sub, level + 1, out)?,
                    None | Some(Prop::Null) => {}
                    Some(_) => return Err("an item's items is a list".into()),
                }
            }
            _ => return Err("an item is a string or { text, items }".into()),
        }
    }
    Ok(())
}

/// The listed items, or why they are not a list.
fn item_list(value: Option<Prop>, owner: &str) -> Result<Vec<(String, u32)>, String> {
    let Some(Prop::List(list)) = value else {
        return Err(format!("a {owner} has items"));
    };
    if list.is_empty() {
        return Err(format!("a {owner} has items"));
    }
    let mut out = Vec::new();
    items(&list, 0, &mut out)?;
    Ok(out)
}

/// A shape that fills the placeholder `type` (and `idx`) of its layout. `items` writes
/// one paragraph per item that states only its level, so the bullets and indents come
/// from the layout.
pub(super) fn placeholder(mut call: Call<'_>) -> Expanded {
    let ty = call.take("type");
    let idx = call.take("idx");
    let listed = call.take("items");
    let mut placeholder = BTreeMap::new();
    if let Some(t) = ty {
        placeholder.insert("type".to_string(), t);
    }
    if let Some(i) = idx {
        placeholder.insert("idx".to_string(), i);
    }
    let mut props = BTreeMap::new();
    props.insert("placeholder".to_string(), Prop::Object(placeholder));
    // A placeholder cannot be grouped, as PowerPoint marks it.
    props.insert(
        "nvSpPr".to_string(),
        obj([(
            "cNvSpPr",
            obj([("spLocks", obj([("noGrp", Prop::Bool(true))]))]),
        )]),
    );
    let children = match listed {
        Some(list) => {
            if !call.children.is_empty() {
                return Err("takes items or children, not both".into());
            }
            item_list(Some(list), "Placeholder with items")?
                .into_iter()
                .map(|(t, level)| {
                    let mut p = BTreeMap::new();
                    if level > 0 {
                        p.insert("level".to_string(), num(f64::from(level)));
                    }
                    Child::from(node("P", p, vec![Child::Text(t)]))
                })
                .collect()
        }
        None => paragraphs(call.children)?,
    };
    props.extend(call.props);
    Ok(node("Shape", props, children))
}

/// `call`, a call of `component`, with the type that writes and its index where the call gives none.
fn typed(call: &mut Call<'_>, component: PlaceholderComponent) {
    let idx = (component.idx != 0).then(|| ("idx", num(component.idx as f64)));
    for (name, value) in [("type", text(component.kind))].into_iter().chain(idx) {
        if call.props.get(name).is_none_or(|p| *p == Prop::Null) {
            call.props.insert(name.to_string(), value);
        }
    }
}

/// `call`, a call of `component`, as the placeholder that writes.
fn placeholder_of(mut call: Call<'_>, component: PlaceholderComponent) -> Expanded {
    typed(&mut call, component);
    let children = call.children;
    placeholder(call.handed_to(PLACEHOLDER, children))
}

pub(super) fn title(call: Call<'_>) -> Expanded {
    placeholder_of(call, TITLE)
}

pub(super) fn centered_title(call: Call<'_>) -> Expanded {
    placeholder_of(call, CENTERED_TITLE)
}

pub(super) fn subtitle(call: Call<'_>) -> Expanded {
    placeholder_of(call, SUBTITLE)
}

pub(super) fn footer(call: Call<'_>) -> Expanded {
    placeholder_of(call, FOOTER)
}

/// The placeholder `component` writes, holding the call's children, its paragraphs or text and
/// runs that become one paragraph, or one paragraph of `field` when it has none.
fn field_placeholder(mut call: Call<'_>, component: PlaceholderComponent, field: Node) -> Expanded {
    let children = if call.children.is_empty() {
        vec![Child::from(node(
            "P",
            BTreeMap::new(),
            vec![Child::from(field)],
        ))]
    } else {
        paragraphs(call.children)?
    };
    typed(&mut call, component);
    placeholder(call.handed_to(PLACEHOLDER, &children))
}

/// The slide number, in the slide number placeholder.
pub(super) fn slide_number(call: Call<'_>) -> Expanded {
    let field = field("slidenum", "‹#›");
    field_placeholder(call, SLIDE_NUMBER, field)
}

/// The date, in the date placeholder: a date field of `format` that PowerPoint keeps
/// current, or the text given.
pub(super) fn date_time(mut call: Call<'_>) -> Expanded {
    let format = match call.take("format") {
        Some(f) => js::string(&f),
        None => "datetime1".to_string(),
    };
    let field = field(&format, "");
    field_placeholder(call, DATE_TIME, field)
}

fn field(kind: &str, shown: &str) -> Node {
    let mut props = BTreeMap::new();
    props.insert("type".to_string(), text(kind));
    node("Field", props, vec![Child::Text(shown.to_string())])
}

/// A text box: a rectangle that holds text, at a frame.
pub(super) fn text_box(call: Call<'_>) -> Expanded {
    let mut props = BTreeMap::new();
    props.insert(
        "nvSpPr".to_string(),
        obj([("cNvSpPr", obj([("txBox", Prop::Bool(true))]))]),
    );
    props.insert("geometry".to_string(), text("rect"));
    let children = paragraphs(call.children)?;
    props.extend(call.props);
    Ok(node("Shape", props, children))
}

/// The bullet's hang and each level's step, in EMU.
const HANG: f64 = 228_600.0;
const LEVEL_STEP: f64 = 457_200.0;

/// A bulleted list of `items` in a text box at `frame`, or in the placeholder
/// `placeholder` names.
pub(super) fn bullet_list(mut call: Call<'_>) -> Expanded {
    let list = item_list(call.take("items"), "BulletList")?;
    let bullet = call
        .take("bullet")
        .unwrap_or_else(|| obj([("char", text("•")), ("font", text("Arial"))]));
    let children: Vec<Child> = list
        .into_iter()
        .map(|(t, level)| {
            let level = f64::from(level);
            let mut p = BTreeMap::new();
            p.insert("level".to_string(), num(level));
            p.insert("bullet".to_string(), bullet.clone());
            p.insert("marginLeft".to_string(), num(HANG + level * LEVEL_STEP));
            p.insert("indent".to_string(), num(-HANG));
            Child::from(node("P", p, vec![Child::Text(t)]))
        })
        .collect();
    // A falsy placeholder is no placeholder, and a text box takes none.
    match call.take("placeholder").filter(js::truthy) {
        Some(placeholder) => {
            call.props.insert("placeholder".to_string(), placeholder);
            Ok(node("Shape", call.props, children))
        }
        None => Ok(node("TextBox", call.props, children)),
    }
}
