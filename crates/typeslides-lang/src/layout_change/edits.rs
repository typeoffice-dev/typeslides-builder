//! The edits that change a slide's layout as its plan says.

use typecore_lang::ast::{AstEdit, Target, node_at};
use typecore_lang::{QueryError, Rect};
use typecore_registry::{Child, Node};
use typeslides_model::placeholders::index;
use typeslides_registry::placeholders::{
    PLACEHOLDER, PlaceholderComponent, PlaceholderForm, StatedPlaceholder,
};

use super::{LayoutChangePlan, LayoutChoice, PlaceholderRef, Treatment};

/// A length as a prop writes it: in the deck's unit where that is exact, else in EMU.
fn length(value: f64, emu: i64, unit: &str) -> String {
    let exact = match unit {
        "in" => (emu * 1000) % 914_400 == 0,
        _ => (emu * 1000) % 360_000 == 0,
    };
    if exact {
        format!("{value}{unit}")
    } else {
        format!("{emu}emu")
    }
}

fn frame_literal(frame: &Rect) -> String {
    let unit = frame.unit.as_str();
    format!(
        "{{ x: {:?}, y: {:?}, width: {:?}, height: {:?} }}",
        length(frame.x, frame.emu.x, unit),
        length(frame.y, frame.emu.y, unit),
        length(frame.width, frame.emu.cx, unit),
        length(frame.height, frame.emu.cy, unit),
    )
}

/// The edits that make `node`, the element at `target`, state the placeholder `to` in the form it
/// states its own. A component of one placeholder type becomes the one that writes `to`, else a
/// `Placeholder`.
fn restated(node: &Node, target: &Target, to: &PlaceholderRef) -> Result<Vec<AstEdit>, QueryError> {
    let set = |prop: &str, value: String| AstEdit::SetProp {
        target: target.clone(),
        prop: prop.into(),
        value,
    };
    let stated = StatedPlaceholder::of(node);
    let form = stated.map(|stated| stated.form);
    let component = match form {
        Some(PlaceholderForm::Prop) => {
            let value = match to.idx {
                Some(i) => format!("{{ type: {:?}, idx: {i} }}", to.type_),
                None => format!("{{ type: {:?} }}", to.type_),
            };
            return Ok(vec![set("placeholder", value)]);
        }
        Some(PlaceholderForm::Any) => None,
        Some(PlaceholderForm::Component(_)) => {
            PlaceholderComponent::writing(&to.type_, index(to.idx))
        }
        Some(PlaceholderForm::Schema) | None => {
            return Err(QueryError::edit(format!(
                "{}: <{}> states its placeholder in no prop a move can write",
                node.path, node.component
            )));
        }
    };
    let mut edits = Vec::new();
    let tag = component.map_or(PLACEHOLDER, |c| c.name);
    let renamed = tag != node.component;
    if renamed {
        edits.push(AstEdit::RenameTag {
            target: target.clone(),
            to: tag.into(),
        });
    }
    let retyped = stated.map(|stated| stated.type_name()) != Some(to.type_.as_str());
    if component.is_none() && (renamed || retyped) {
        edits.push(set("type", format!("{:?}", to.type_)));
    }
    let unstated = component.map_or(0, |c| c.idx);
    if index(to.idx) != unstated {
        edits.push(set("idx", index(to.idx).to_string()));
    } else if node.props.contains_key("idx") {
        edits.push(AstEdit::RemoveProp {
            target: target.clone(),
            prop: "idx".into(),
        });
    }
    Ok(edits)
}

/// The edits of a layout change: the slide's `layout`, the index of the pair where the plan says
/// the change writes it, and for each placeholder the plan leaves without a pair the treatment
/// `choices` name for it, its first (keep it where it stands) when they name none. A plan on the
/// layout the slide follows already writes the treatments chosen alone. A placeholder chosen to
/// move to the very one it pairs with, or moved on the layout its slide has, stands where the
/// layout places it: its own `frame` goes. The icon of a `Sound` has no other place than its frame,
/// so it keeps that.
pub fn layout_change_edits(
    tree: &Node,
    plan: &LayoutChangePlan,
    choices: &[LayoutChoice],
) -> Result<Vec<AstEdit>, QueryError> {
    let node_of = |element: &str| {
        node_at(tree, element).ok_or_else(|| QueryError::NoElement {
            element: element.to_string(),
        })
    };
    let slide = node_of(&plan.slide)?;
    let at = |element: &str| Target::Path {
        element: element.to_string(),
    };
    let stays = plan.from == plan.to;
    let mut edits = Vec::new();
    if !stays {
        edits.push(AstEdit::SetProp {
            target: at(&plan.slide),
            prop: "layout".into(),
            value: format!("{:?}", plan.to),
        });
    }
    let has_frame = |element: &str| {
        node_at(slide, element)
            .is_some_and(|node| node.component != "Sound" && node.props.contains_key("frame"))
    };
    let unplaced = |element: &str| AstEdit::RemoveProp {
        target: at(element),
        prop: "frame".into(),
    };
    for change in &plan.placeholders {
        let Some(pair) = &change.paired else { continue };
        let mut chosen = choices.iter().filter(|c| c.element == change.element);
        let to_pair = chosen.any(|c| match &c.treatment {
            Treatment::Move { to } => to == pair,
            Treatment::Keep { .. } | Treatment::Notes { .. } => false,
        });
        if to_pair && has_frame(&change.element) {
            edits.push(unplaced(&change.element));
        }
        if change.writes_index {
            let goes_with = PlaceholderRef {
                type_: change.placeholder.type_.clone(),
                idx: pair.idx,
            };
            let node = node_of(&change.element)?;
            edits.extend(restated(node, &at(&change.element), &goes_with)?);
        }
    }
    let mut notes = Vec::new();
    for change in plan.placeholders.iter().filter(|c| c.paired.is_none()) {
        let chosen = choices.iter().find(|c| c.element == change.element);
        if let Some(c) = chosen
            && !change.treatments.contains(&c.treatment)
        {
            return Err(QueryError::edit(format!(
                "{}: the plan offers no such treatment",
                c.element
            )));
        }
        let default = change.treatments.first().filter(|_| !stays);
        let Some(treatment) = chosen.map(|c| &c.treatment).or(default) else {
            continue;
        };
        let target = at(&change.element);
        match treatment {
            Treatment::Keep { frame } => edits.push(AstEdit::SetProp {
                target,
                prop: "frame".into(),
                value: frame_literal(frame),
            }),
            Treatment::Move { to } => {
                if stays && has_frame(&change.element) {
                    edits.push(unplaced(&change.element));
                }
                edits.extend(restated(node_of(&change.element)?, &target, to)?);
            }
            Treatment::Notes { paragraphs } => {
                notes.extend(paragraphs.iter().map(|p| {
                    format!(
                        "<P>{{{}}}</P>",
                        serde_json::to_string(p).unwrap_or_default()
                    )
                }));
                edits.push(AstEdit::Remove { target });
            }
        }
    }
    if !notes.is_empty() {
        let existing = slide.children.iter().find_map(|c| match c {
            Child::Node(n) if n.component == "Notes" => Some(n),
            _ => None,
        });
        edits.push(match existing {
            Some(n) => AstEdit::Append {
                target: at(&n.path.to_string()),
                tsx: notes.concat(),
            },
            None => AstEdit::Append {
                target: at(&plan.slide),
                tsx: format!("<Notes>{}</Notes>", notes.concat()),
            },
        });
    }
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use typecore_registry::Prop;

    use super::*;

    fn element(component: &str, props: &[(&str, Prop)]) -> Node {
        let mut node = Node::new(component);
        let props = props.iter();
        node.props = props.map(|(k, v)| ((*k).to_string(), v.clone())).collect();
        node
    }

    fn text(value: &str) -> Prop {
        Prop::String(value.into())
    }

    /// The edits that make `node` the placeholder of `type_` and `idx`, one word each.
    fn said(node: &Node, type_: &str, idx: Option<i64>) -> Result<Vec<String>, String> {
        let to = PlaceholderRef {
            type_: type_.into(),
            idx,
        };
        let target = Target::Path {
            element: "Slide/it".into(),
        };
        let edits = restated(node, &target, &to).map_err(|e| e.to_string())?;
        let said = edits.into_iter().map(|edit| match edit {
            AstEdit::SetProp { prop, value, .. } => format!("{prop}={value}"),
            AstEdit::RemoveProp { prop, .. } => format!("-{prop}"),
            AstEdit::RenameTag { to, .. } => format!("<{to}>"),
            other => format!("{other:?}"),
        });
        Ok(said.collect())
    }

    /// A component of one placeholder type keeps its tag while it can write the placeholder, and
    /// becomes a `Placeholder` that states the type and the index where it cannot.
    #[test]
    fn an_element_states_the_placeholder_in_the_form_it_has() {
        let title = element("Title", &[]);
        assert_eq!(said(&title, "title", None).unwrap(), Vec::<String>::new());
        assert_eq!(said(&title, "ctrTitle", None).unwrap(), ["<CenteredTitle>"]);
        assert_eq!(
            said(&title, "title", Some(3)).unwrap(),
            ["<Placeholder>", "type=\"title\"", "idx=3"]
        );
        let subtitle = element("Subtitle", &[]);
        assert_eq!(
            said(&subtitle, "body", Some(2)).unwrap(),
            ["<Placeholder>", "type=\"body\"", "idx=2"]
        );
        let date = element("DateTime", &[]);
        assert_eq!(said(&date, "dt", Some(16)).unwrap(), ["idx=16"]);
        let date = element("DateTime", &[("idx", Prop::Number(16.0))]);
        assert_eq!(said(&date, "dt", Some(10)).unwrap(), ["-idx"]);
        let any = [("type", text("body")), ("idx", Prop::Number(4.0))];
        let any = element("Placeholder", &any);
        assert_eq!(said(&any, "body", Some(1)).unwrap(), ["idx=1"]);
        assert_eq!(
            said(&any, "title", None).unwrap(),
            ["type=\"title\"", "-idx"]
        );
        let picture = element("Picture", &[("placeholder", Prop::Bool(true))]);
        assert_eq!(
            said(&picture, "pic", Some(1)).unwrap(),
            ["placeholder={ type: \"pic\", idx: 1 }"]
        );
        assert_eq!(
            said(&picture, "pic", None).unwrap(),
            ["placeholder={ type: \"pic\" }"]
        );
    }

    #[test]
    fn an_element_that_states_no_placeholder_in_a_prop_is_refused() {
        let plain = element("Shape", &[]);
        let error = said(&plain, "body", Some(1)).expect_err("nothing to write it in");
        assert!(
            error.contains("states its placeholder in no prop"),
            "{error}"
        );
    }
}
