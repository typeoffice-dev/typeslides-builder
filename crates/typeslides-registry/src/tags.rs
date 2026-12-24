//! A presentation's tag lists: the parts a `tags` prop writes in place of the relationship of
//! `p:CT_TagsData@r:id`, which the deck builder puts into the deck's tag parts.

use std::any::Any;

use typecore_model::relationship::{ProductTarget, RelTarget};
use typeslides_model::deck::TAGS_RELATIONSHIP;
use typeslides_model::schema::p;

use typecore_registry::diagnostic::Code;
use typecore_registry::node::Prop;
use typecore_registry::product::PartWrite;
use typecore_registry::units::lexical;
use typecore_registry::write::Writer;

/// The parts a presentation's writer holds: the tag lists written so far, across parts, by the
/// index a tags target names.
#[derive(Debug, Default)]
pub(crate) struct PresentationParts {
    pub(crate) tags: Vec<p::TagList>,
    /// The deck's tag lists that stand before `tags`, which a tags target counts too.
    pub(crate) before: usize,
}

/// A presentation writer's parts, before it writes anything.
pub(crate) fn new_parts() -> Box<dyn Any> {
    Box::new(PresentationParts::default())
}

/// The presentation's parts `writer` holds; `None` when it was made from a registration that
/// writes other parts.
pub(crate) fn parts<'w>(writer: &'w Writer<'_>) -> Option<&'w PresentationParts> {
    writer.parts.downcast_ref()
}

/// The presentation's parts `writer` holds, to change.
pub(crate) fn parts_mut<'w>(writer: &'w mut Writer<'_>) -> Option<&'w mut PresentationParts> {
    writer.parts.downcast_mut()
}

/// A tag list written in place of its relationship (`tags: { name: value }`, or
/// `[[name, value], ...]` for tags in an order of their own): the list joins the deck's tag
/// parts and the attribute takes the relationship to it. An object's tags are written in name
/// order, a list's in its order. Names are written in upper case, as PowerPoint stores them, so
/// two names that differ only in case are refused.
pub(crate) fn write_tag_list(parts: &mut dyn Any, _: &str, _: &str, value: &Prop) -> PartWrite {
    const FORM: &str = "tags is { name: value } or [[name, value], ...]";
    let refused = |message: String| PartWrite {
        relationship: None,
        findings: vec![(Code::ValueInvalid, message)],
    };
    let Some(parts) = parts.downcast_mut::<PresentationParts>() else {
        return refused("tags are written into a presentation's parts".into());
    };
    let pairs: Vec<(&str, &Prop)> = match value {
        Prop::Object(tags) => tags.iter().map(|(n, v)| (n.as_str(), v)).collect(),
        Prop::List(items) => {
            let mut pairs = Vec::new();
            for item in items {
                match item {
                    Prop::List(pair) => match pair.as_slice() {
                        [Prop::String(name), v] => pairs.push((name.as_str(), v)),
                        _ => return refused(FORM.into()),
                    },
                    _ => return refused(FORM.into()),
                }
            }
            pairs
        }
        _ => return refused(FORM.into()),
    };
    let mut findings = Vec::new();
    let mut named: Vec<(String, String)> = Vec::new();
    for (name, v) in pairs {
        let upper = name.to_uppercase();
        if named.iter().any(|(n, _)| *n == upper) {
            findings.push((
                Code::ValueInvalid,
                format!("tag {name}: another tag differs from it only in case"),
            ));
            continue;
        }
        match lexical("String", v) {
            Ok(val) => named.push((upper, val)),
            Err(e) => findings.push((Code::ValueInvalid, format!("tag {name}: {e}"))),
        }
    }
    if matches!(value, Prop::Object(_)) {
        named.sort();
    }
    let list = p::TagList {
        tag: named
            .into_iter()
            .map(|(name, val)| p::StringTag {
                name: Some(name),
                val: Some(val),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let index = parts.before + parts.tags.len();
    parts.tags.push(list);
    PartWrite {
        relationship: Some((
            TAGS_RELATIONSHIP,
            RelTarget::Product(ProductTarget::Part(index)),
        )),
        findings,
    }
}
