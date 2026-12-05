//! What a presentation's part tells the `Box` walk (typecore-registry's boxes): the
//! components that write a shape-tree element, the group a `Box` is written as, and the
//! placeholder a `Box`'s `area` takes the frame of.

use typecore_registry::diagnostic::{Code, Diagnostic};
use typecore_registry::layout::ElementKind;
use typecore_registry::node::{Node, Prop};
use typeslides_model::schema::p::PlaceholderType;

use crate::Registry;
use crate::layout::Area;

/// The placeholder types an `area` names (`p:ST_PlaceholderType`).
const PLACEHOLDER_TYPES: &[&str] = &[
    "title", "body", "ctrTitle", "subTitle", "dt", "sldNum", "ftr", "hdr", "obj", "chart", "tbl",
    "clipArt", "dgm", "media", "sldImg", "pic",
];

/// Takes a `Box`'s `area` off: the placeholder whose frame the `Box` takes. A `Box` with
/// an area is placed by it, so it states no position, inset or size of its own, and it
/// stands at the top of its part, where the frame is the slide's.
pub(crate) fn take_area(
    node: &mut Node,
    in_box: bool,
    findings: &mut Vec<Diagnostic>,
) -> Option<Area> {
    let value = node.props.remove("area")?;
    let invalid = |message: String| {
        Diagnostic::new(Code::ValueInvalid, message)
            .prop("area")
            .at(&*node)
    };
    let placeholder = match &value {
        Prop::Object(o) => match o.get("placeholder") {
            Some(Prop::Object(p)) if o.len() == 1 => Some(p),
            _ => None,
        },
        _ => None,
    };
    let Some(placeholder) = placeholder else {
        findings.push(invalid(
            "area is { placeholder: { type, idx } }, the placeholder whose frame the Box takes"
                .into(),
        ));
        return None;
    };
    let ty = match placeholder.get("type") {
        Some(Prop::String(t)) if PlaceholderType::from_token(t).is_some() => t.clone(),
        other => {
            findings.push(
                invalid(format!(
                    "area.placeholder.type is a placeholder type, not {other:?}"
                ))
                .expected(PLACEHOLDER_TYPES.iter().copied()),
            );
            return None;
        }
    };
    let idx = match placeholder.get("idx") {
        None | Some(Prop::Null) => None,
        Some(Prop::Number(n)) if *n >= 0.0 && n.fract() == 0.0 && *n <= f64::from(u32::MAX) => {
            Some(*n as u32)
        }
        Some(other) => {
            findings.push(invalid(format!(
                "area.placeholder.idx is a whole number from 0, not {other:?}"
            )));
            return None;
        }
    };
    if placeholder.keys().any(|k| k != "type" && k != "idx") {
        findings.push(invalid("area.placeholder takes type and idx".into()));
        return None;
    }
    if in_box {
        findings.push(invalid(
            "a Box inside a Box takes its place from its container, not an area".into(),
        ));
        return None;
    }
    let placed: Vec<&str> = ["position", "inset", "width", "height"]
        .into_iter()
        .filter(|p| node.props.contains_key(*p))
        .collect();
    if !placed.is_empty() {
        findings.push(invalid(format!(
            "a Box placed by its area takes no {}",
            placed.join(", ")
        )));
        return None;
    }
    Some(Area {
        placeholder: ty,
        idx,
    })
}

/// The shape-tree element a component writes, if it writes one: what a `Box` lays out.
pub(crate) fn element_kind(r: &Registry, component: &str) -> Option<ElementKind> {
    if component == r.component_name("p:CT_Shape") {
        Some(ElementKind::Shape)
    } else if component == r.component_name("p:CT_Picture") {
        Some(ElementKind::Picture)
    } else if component == r.component_name("p:CT_GraphicalObjectFrame")
        || ["Chart", "ExtendedChart", "SmartArt", "Diagram"].contains(&component)
    {
        Some(ElementKind::Frame)
    } else if component == r.component_name("p:CT_Connector") {
        Some(ElementKind::Connector)
    } else if component == r.component_name("p:CT_GroupShape") {
        Some(ElementKind::Group)
    } else {
        None
    }
}
