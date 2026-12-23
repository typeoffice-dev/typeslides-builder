//! Where a value a component that reads the deck structure writes comes from
//! ([`ProductLang::structure_value`](typecore_lang::ProductLang::structure_value)): `items.<i>`
//! of an `Agenda` is the name of its section `i`, written at that `Section`'s `name`;
//! `items.<i>` of a `Footnotes` or a `SourceList` is the text of its footnote `i`, written as
//! the children of the first of that footnote's `Footnote`s that state one; `items.<i>.number`
//! of these, `number` of a `Footnote` and `text` of a `SlideRef` are computed from the
//! structure.

use typecore_lang::StructureValue;
use typecore_registry::{Child, Node, Prop};
use typeslides_registry::structure::{DeckStructure, FootnoteEntry, footnote_text};
use typeslides_registry::{PRESENTATION_COMPONENTS, Registry};

/// Where the value at `path` of `node` comes from, when a structure component writes it.
pub(crate) fn structure_value(tree: &Node, node: &Node, path: &[String]) -> Option<StructureValue> {
    let parts: Vec<&str> = path.iter().map(String::as_str).collect();
    let item = |i: &str| i.parse::<usize>().ok();
    let (component, index) = match (node.component.as_str(), parts.as_slice()) {
        ("Footnote", ["number"]) | ("SlideRef", ["text"]) => return Some(StructureValue::Computed),
        ("Agenda" | "Footnotes" | "SourceList", ["items", i, "number"]) if item(i).is_some() => {
            return Some(StructureValue::Computed);
        }
        (c @ ("Agenda" | "Footnotes" | "SourceList"), ["items", i]) => (c, item(i)?),
        _ => return None,
    };
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let structure = DeckStructure::of(&registry, tree);
    if component == "Agenda" {
        return Some(match sections(tree).nth(index) {
            Some(section) => StructureValue::At {
                element: section.path.to_string(),
                path: vec!["name".to_string()],
            },
            None => StructureValue::Unwritten,
        });
    }
    let entry: Option<&FootnoteEntry> = if component == "SourceList" {
        structure.footnotes.get(index)
    } else {
        slide_of(tree, node)
            .and_then(|slide| structure.key_at(&slide.path))
            .and_then(|key| structure.slide(key))
            .and_then(|slide| slide.footnotes.get(index))
            .and_then(|n| structure.footnotes.get(*n as usize - 1))
    };
    let at = entry
        .and_then(|entry| first_footnote(tree, entry))
        .and_then(|first| {
            let text = first
                .children
                .iter()
                .position(|c| matches!(c, Child::Text(_)))?;
            Some(StructureValue::At {
                element: first.path.to_string(),
                path: vec!["children".to_string(), text.to_string()],
            })
        });
    Some(at.unwrap_or(StructureValue::Unwritten))
}

/// The deck's `Section`s, in order.
fn sections(tree: &Node) -> impl Iterator<Item = &Node> {
    tree.children.iter().filter_map(|c| match c {
        Child::Node(n) if n.component == "Section" => Some(&**n),
        _ => None,
    })
}

/// The `Slide` that holds `node`.
fn slide_of<'t>(tree: &'t Node, node: &Node) -> Option<&'t Node> {
    fn walk<'t>(at: &'t Node, target: &Node, slide: Option<&'t Node>) -> Option<Option<&'t Node>> {
        let slide = if at.component == "Slide" {
            Some(at)
        } else {
            slide
        };
        if std::ptr::eq(at, target) {
            return Some(slide);
        }
        at.children.iter().find_map(|c| match c {
            Child::Node(n) => walk(n, target, slide),
            _ => None,
        })
    }
    walk(tree, node, None).flatten()
}

/// The `Footnote` that states the text of `entry`: the first of its identity in the deck, in
/// tree order, with a text.
fn first_footnote<'t>(tree: &'t Node, entry: &FootnoteEntry) -> Option<&'t Node> {
    if tree.component == "Footnote" {
        let text = footnote_text(tree);
        let named = match tree.props.get("id") {
            Some(Prop::String(id)) => entry.id.as_deref() == Some(id) && !text.is_empty(),
            _ => entry.id.is_none() && text == entry.text,
        };
        if named {
            return Some(tree);
        }
    }
    tree.children.iter().find_map(|c| match c {
        Child::Node(n) => first_footnote(n, entry),
        _ => None,
    })
}
