//! The placeholder an element of a deck states, in every form a deck writes one: a component of one
//! placeholder type (`<Title>`), `<Placeholder type idx>`, the `placeholder` prop of a shape, a
//! picture or a frame, and the schema's own `nvPr.ph`.

use std::collections::BTreeMap;

use typecore_ooxml::Value;
use typecore_registry::node::{Node, Prop};
use typeslides_model::schema::p::PlaceholderType;

/// A component that writes placeholders of one type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceholderComponent {
    pub name: &'static str,
    /// The type, as the schema names it.
    pub kind: &'static str,
    /// The index it states where its props give none; 0, the schema's default, is left out.
    pub idx: i64,
    /// Whether it has the prop `idx`.
    pub takes_idx: bool,
}

pub const TITLE: PlaceholderComponent = fixed("Title", "title", 0);
pub const CENTERED_TITLE: PlaceholderComponent = fixed("CenteredTitle", "ctrTitle", 0);
pub const SUBTITLE: PlaceholderComponent = fixed("Subtitle", "subTitle", 1);
pub const DATE_TIME: PlaceholderComponent = indexed("DateTime", "dt", 10);
pub const FOOTER: PlaceholderComponent = indexed("Footer", "ftr", 11);
pub const SLIDE_NUMBER: PlaceholderComponent = indexed("SlideNumber", "sldNum", 12);

/// The components that write placeholders of one type each.
pub const PLACEHOLDER_COMPONENTS: [PlaceholderComponent; 6] = [
    TITLE,
    CENTERED_TITLE,
    SUBTITLE,
    DATE_TIME,
    FOOTER,
    SLIDE_NUMBER,
];

/// The component that writes a placeholder of any type and index.
pub const PLACEHOLDER: &str = "Placeholder";

const fn fixed(name: &'static str, kind: &'static str, idx: i64) -> PlaceholderComponent {
    PlaceholderComponent {
        name,
        kind,
        idx,
        takes_idx: false,
    }
}

const fn indexed(name: &'static str, kind: &'static str, idx: i64) -> PlaceholderComponent {
    PlaceholderComponent {
        name,
        kind,
        idx,
        takes_idx: true,
    }
}

impl PlaceholderComponent {
    /// The one named `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        PLACEHOLDER_COMPONENTS.into_iter().find(|c| c.name == name)
    }

    /// The one that can write a placeholder of the type `kind` and the index `idx`.
    #[must_use]
    pub fn writing(kind: &str, idx: i64) -> Option<Self> {
        PLACEHOLDER_COMPONENTS
            .into_iter()
            .find(|c| c.kind == kind && (c.takes_idx || c.idx == idx))
    }
}

/// Whether `name` is a component that writes a placeholder and nothing else.
#[must_use]
pub fn is_placeholder_component(name: &str) -> bool {
    name == PLACEHOLDER || PlaceholderComponent::named(name).is_some()
}

/// The form an element states its placeholder in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceholderForm {
    /// The element is one of [`PLACEHOLDER_COMPONENTS`].
    Component(PlaceholderComponent),
    /// The element is a [`PLACEHOLDER`], with the props `type` and `idx`.
    Any,
    /// The prop `placeholder`.
    Prop,
    /// The schema's `nvPr.ph`.
    Schema,
}

/// The placeholder an element states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatedPlaceholder<'n> {
    /// The type, where the element states one.
    pub kind: Option<&'n str>,
    /// The index, where the element states one or its component does.
    pub idx: Option<i64>,
    pub form: PlaceholderForm,
}

impl<'n> StatedPlaceholder<'n> {
    /// That of `node`; none for an element that is no placeholder.
    #[must_use]
    pub fn of(node: &'n Node) -> Option<Self> {
        if let Some(component) = PlaceholderComponent::named(&node.component) {
            return Some(StatedPlaceholder {
                kind: Some(component.kind),
                idx: index_of(&node.props).or((component.idx != 0).then_some(component.idx)),
                form: PlaceholderForm::Component(component),
            });
        }
        if node.component == PLACEHOLDER {
            return Some(Self::in_props(&node.props, PlaceholderForm::Any));
        }
        match node.props.get("placeholder") {
            None | Some(Prop::Null) => {
                let framed = match node.props.get("graphicFrame") {
                    Some(Prop::Object(frame)) => in_schema(frame),
                    _ => None,
                };
                let ph = in_schema(&node.props).or(framed)?;
                Self::in_prop(ph, PlaceholderForm::Schema)
            }
            Some(ph) => Self::in_prop(ph, PlaceholderForm::Prop),
        }
    }

    /// The name of its type: `obj`, the schema's default, where it states none.
    #[must_use]
    pub fn type_name(&self) -> &'n str {
        self.kind.unwrap_or("obj")
    }

    /// The type of that name.
    #[must_use]
    pub fn placeholder_type(&self) -> PlaceholderType {
        PlaceholderType::parse(self.type_name()).unwrap_or(PlaceholderType::Obj)
    }

    fn in_prop(ph: &'n Prop, form: PlaceholderForm) -> Option<Self> {
        match ph {
            Prop::Object(ph) => Some(Self::in_props(ph, form)),
            Prop::Bool(true) => Some(StatedPlaceholder {
                kind: None,
                idx: None,
                form,
            }),
            _ => None,
        }
    }

    fn in_props(props: &'n BTreeMap<String, Prop>, form: PlaceholderForm) -> Self {
        StatedPlaceholder {
            kind: match props.get("type") {
                Some(Prop::String(kind)) => Some(kind),
                _ => None,
            },
            idx: index_of(props),
            form,
        }
    }
}

fn index_of(props: &BTreeMap<String, Prop>) -> Option<i64> {
    match props.get("idx") {
        Some(Prop::Number(n)) => Some(*n as i64),
        Some(Prop::String(s)) => s.parse().ok(),
        _ => None,
    }
}

/// The `nvPr.ph` of an element's props in the schema's form, which a lifted component has in its
/// `graphicFrame`.
fn in_schema(props: &BTreeMap<String, Prop>) -> Option<&Prop> {
    let non_visual = ["nvSpPr", "nvPicPr", "nvGraphicFramePr", "nvCxnSpPr"];
    non_visual.iter().find_map(|nv| match props.get(*nv) {
        Some(Prop::Object(nv)) => match nv.get("nvPr") {
            Some(Prop::Object(nv_pr)) => nv_pr.get("ph"),
            _ => None,
        },
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(component: &str, props: &[(&str, Prop)]) -> Node {
        let mut node = Node::new(component);
        node.props = object(props);
        node
    }

    fn object(props: &[(&str, Prop)]) -> BTreeMap<String, Prop> {
        let props = props.iter();
        props.map(|(k, v)| ((*k).to_string(), v.clone())).collect()
    }

    fn ph(kind: &str, idx: f64) -> Prop {
        let kind = Prop::String(kind.into());
        Prop::Object(object(&[("type", kind), ("idx", Prop::Number(idx))]))
    }

    fn read(node: &Node) -> Option<(Option<String>, Option<i64>, PlaceholderForm)> {
        let stated = StatedPlaceholder::of(node)?;
        Some((stated.kind.map(str::to_string), stated.idx, stated.form))
    }

    #[test]
    fn every_form_an_element_states_its_placeholder_in_is_read() {
        let text = |kind: &str| Some(kind.to_string());
        let title = PlaceholderForm::Component(TITLE);
        assert_eq!(
            read(&node("Title", &[])),
            Some((text("title"), None, title))
        );
        let footer = PlaceholderForm::Component(FOOTER);
        assert_eq!(
            read(&node("Footer", &[])),
            Some((text("ftr"), Some(11), footer))
        );
        assert_eq!(
            read(&node("Footer", &[("idx", Prop::Number(4.0))])),
            Some((text("ftr"), Some(4), footer))
        );
        let any = [
            ("type", Prop::String("body".into())),
            ("idx", Prop::Number(2.0)),
        ];
        assert_eq!(
            read(&node("Placeholder", &any)),
            Some((text("body"), Some(2), PlaceholderForm::Any))
        );
        assert_eq!(
            read(&node("Picture", &[("placeholder", ph("pic", 1.0))])),
            Some((text("pic"), Some(1), PlaceholderForm::Prop))
        );
        let inside = |nv: &str| {
            let nv_pr = Prop::Object(object(&[("ph", ph("tbl", 3.0))]));
            object(&[(nv, Prop::Object(object(&[("nvPr", nv_pr)])))])
        };
        let mut shape = node("Shape", &[]);
        shape.props = inside("nvSpPr");
        let schema = Some((text("tbl"), Some(3), PlaceholderForm::Schema));
        assert_eq!(read(&shape), schema);
        let frame = Prop::Object(inside("nvGraphicFramePr"));
        assert_eq!(read(&node("Chart", &[("graphicFrame", frame)])), schema);
        assert_eq!(read(&node("Shape", &[("placeholder", Prop::Null)])), None);
        assert_eq!(read(&node("Shape", &[])), None);
    }

    #[test]
    fn a_component_writes_the_index_it_states_or_takes() {
        let writing = |kind: &str, idx| PlaceholderComponent::writing(kind, idx).map(|c| c.name);
        assert_eq!(writing("title", 0), Some("Title"));
        assert_eq!(writing("title", 5), None);
        assert_eq!(writing("subTitle", 1), Some("Subtitle"));
        assert_eq!(writing("ftr", 4), Some("Footer"));
        assert_eq!(writing("body", 1), None);
    }
}
