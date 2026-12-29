//! Changing a slide's layout (`docs/design/component-model.md`, 「슬라이드 레이아웃」): the
//! `layout` prop is the swap, and each placeholder on the slide pairs with the new layout's
//! by `idx`, then by type. A pair only inherits position and format; it moves no content,
//! so a placeholder holding content that pairs with nothing, or with a placeholder that takes
//! another content, needs a treatment: kept where it stands now with its applied position
//! written as `frame` (the default), moved to another free placeholder of the new layout
//! that takes its content, or, for text, appended to the speaker notes.

use std::ptr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_doc::Built;
use typecore_registry::{Child, Node};
use typeslides_doc::{DeckModel, body_text};
use typeslides_model::resolve::{LayoutPlaceholders, Placed, Scope};
use typeslides_model::schema::p;

use crate::describe::{frame_of, placed, placeholder_type};
use typecore_lang::QueryError;
use typecore_lang::ast::{AstEdit, Target, node_at};
use typecore_lang::{Rect, authoring_unit};

/// What a placeholder holds, or what a layout placeholder takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PlaceholderContent {
    /// A slide's title, centred or not.
    Title,
    /// Body text and a subtitle.
    Text,
    Picture,
    Chart,
    Table,
    Diagram,
    Date,
    Footer,
    SlideNumber,
    Header,
    /// Media, an embedded object, or another graphic frame.
    Other,
}

/// A placeholder by its `type` (`obj` when absent) and `idx`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PlaceholderRef {
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idx: Option<i64>,
}

/// What becomes of a placeholder the new layout does not pair with one that takes its
/// content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "treatment", rename_all = "kebab-case")]
pub enum Treatment {
    /// It stays where it stands now: its applied position is written as its `frame`, so it
    /// draws as it did with nothing to inherit (`placeholder-unpaired` names it).
    Keep { frame: Rect },
    /// It becomes the new layout's placeholder `to`, a free one that takes its content.
    Move { to: PlaceholderRef },
    /// Its text goes to the end of the slide's speaker notes, one paragraph per paragraph,
    /// and the placeholder is taken out.
    Notes { paragraphs: Vec<String> },
}

/// One placeholder of the slide and its pair in the new layout.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PlaceholderChange {
    /// The element that writes the placeholder.
    pub element: String,
    pub placeholder: PlaceholderRef,
    pub holds: PlaceholderContent,
    /// Whether it is a shape with no text: there is no content to find a place for.
    pub empty: bool,
    /// The new layout's placeholder it pairs with, where that one takes its content.
    pub paired: Option<PlaceholderRef>,
    /// What can become of it when it is not paired, the default first; none when paired.
    pub treatments: Vec<Treatment>,
}

/// What changing a slide's layout does to its placeholders.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct LayoutChangePlan {
    /// The `Slide` element.
    pub slide: String,
    pub from: String,
    pub to: String,
    pub placeholders: Vec<PlaceholderChange>,
}

/// The treatment chosen for one placeholder of a plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LayoutChoice {
    pub element: String,
    #[serde(flatten)]
    pub treatment: Treatment,
}

/// The content a placeholder of `type_` is for: what a layout placeholder takes, and what a
/// slide placeholder of that type holds when it is a shape.
fn content_of(type_: &str) -> PlaceholderContent {
    use PlaceholderContent as C;
    match type_ {
        "title" | "ctrTitle" => C::Title,
        "pic" | "clipArt" => C::Picture,
        "chart" => C::Chart,
        "tbl" => C::Table,
        "dgm" => C::Diagram,
        "dt" => C::Date,
        "ftr" => C::Footer,
        "sldNum" => C::SlideNumber,
        "hdr" => C::Header,
        "media" | "sldImg" => C::Other,
        _ => C::Text,
    }
}

/// Whether a layout placeholder takes what a slide placeholder holds: its own content, or,
/// for an `obj` placeholder, any content of the slide's body.
fn accepts(ph: &p::Placeholder, holds: PlaceholderContent) -> bool {
    use PlaceholderContent as C;
    match placeholder_type(ph).as_str() {
        "obj" => matches!(
            holds,
            C::Text | C::Picture | C::Chart | C::Table | C::Diagram | C::Other
        ),
        other => content_of(other) == holds,
    }
}

/// The URI of the graphic data that shows a chart.
const CHART_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
/// The URI of the graphic data that shows a table.
const TABLE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";
/// The URI of the graphic data that shows a diagram.
const DIAGRAM_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

/// Whether `picture` is what a sound or a video is drawn as.
fn carries_media(picture: &p::Picture) -> bool {
    let properties = picture
        .nv_pic_pr
        .as_deref()
        .and_then(|nv| nv.nv_pr.as_deref());
    properties.is_some_and(|properties| properties.choice.is_some())
}

/// What a slide placeholder `ph` on `node` holds: a shape what its type is for, a picture
/// or graphic frame what it shows.
fn holds(node: Placed<'_>, ph: &p::Placeholder) -> PlaceholderContent {
    match node {
        Placed::Shape(_) => content_of(&placeholder_type(ph)),
        Placed::Picture(picture) if carries_media(picture) => PlaceholderContent::Other,
        Placed::Picture(_) => PlaceholderContent::Picture,
        Placed::Frame(f) => {
            let uri = f
                .graphic
                .as_deref()
                .and_then(|g| g.graphic_data.as_deref())
                .and_then(|d| d.uri.as_deref());
            match uri {
                Some(CHART_URI) => PlaceholderContent::Chart,
                Some(TABLE_URI) => PlaceholderContent::Table,
                Some(DIAGRAM_URI) => PlaceholderContent::Diagram,
                _ => PlaceholderContent::Other,
            }
        }
        Placed::Connector(_) => PlaceholderContent::Other,
    }
}

fn reference(ph: &p::Placeholder) -> PlaceholderRef {
    PlaceholderRef {
        type_: placeholder_type(ph),
        idx: ph.idx,
    }
}

/// What changing the slide `slide` (its `Slide` element) to the layout `layout` does to each
/// placeholder it writes: its pair, and for one without a pair that takes its content, the
/// treatments it can have. On the layout the slide follows already the plan tells the
/// placeholders that layout lacks and what can be done about each.
pub fn layout_change_plan(
    built: &Built,
    tree: &Node,
    slide: &str,
    layout: &str,
) -> Result<LayoutChangePlan, QueryError> {
    let deck_model = DeckModel::of(built);
    let deck = &deck_model.deck;
    let index = built
        .sites
        .units
        .iter()
        .position(|s| {
            s.element
                .as_ref()
                .is_some_and(|e| e.path.to_string() == slide)
        })
        .ok_or_else(|| QueryError::NoElement {
            element: slide.to_string(),
        })?;
    let from = &deck.slides[index].layout;
    let (master, target) = deck
        .masters
        .iter()
        .enumerate()
        .find_map(|(mi, m)| {
            m.layouts
                .iter()
                .enumerate()
                .find(|(_, l)| l.key == layout)
                .map(|(li, l)| ((mi, li), l))
        })
        .ok_or_else(|| {
            let ids: Vec<&str> = deck
                .masters
                .iter()
                .flat_map(|m| m.layouts.iter().map(|l| l.key.as_str()))
                .collect();
            QueryError::edit(format!(
                "no master has layout {layout:?}: the layouts are {}",
                ids.join(", ")
            ))
        })?;
    let offered = Scope::layout(deck, master.0, master.1)
        .map_err(|e| QueryError::edit(e.to_string()))?
        .layout_placeholders();
    let scope = Scope::slide(deck, index).map_err(|e| QueryError::edit(e.to_string()))?;
    let unit = authoring_unit(tree);
    let shape_tree = deck.slides[index]
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref());
    let element_of = |at: usize| {
        built
            .sites
            .unit_run(index)
            .iter()
            .find(|s| s.location == [at])
            .and_then(|s| s.site.element.as_ref())
            .map(|e| e.path.to_string())
    };
    let on_target = LayoutPlaceholders::of(target);
    let mut found = Vec::new();
    for (at, node) in placed(shape_tree) {
        let (Some(ph), Some(element)) = (node.placeholder(), element_of(at)) else {
            continue;
        };
        let content = holds(node, ph);
        let pair = on_target.pair(ph).filter(|pair| accepts(pair, content));
        found.push((node, ph, element, content, pair));
    }
    // Placeholders that pair with one layout placeholder would draw over each other: the one
    // of its `idx`, else the first, keeps it, and the others are treated as unpaired.
    for i in 0..found.len() {
        let Some(pair) = found[i].4 else { continue };
        let sharing: Vec<usize> = (0..found.len())
            .filter(|j| found[*j].4.is_some_and(|other| ptr::eq(other, pair)))
            .collect();
        let keeper = sharing
            .iter()
            .copied()
            .find(|j| pair.idx.is_some() && found[*j].1.idx == pair.idx)
            .unwrap_or(sharing[0]);
        if keeper != i {
            found[i].4 = None;
        }
    }
    let taken: Vec<&p::Placeholder> = found.iter().filter_map(|f| f.4).collect();
    let placeholders = found
        .iter()
        .map(|(node, ph, element, content, pair)| {
            let text = match node {
                Placed::Shape(shape) => {
                    Some(shape.tx_body.as_deref().map(body_text).unwrap_or_default())
                }
                _ => None,
            };
            let empty = text.as_ref().is_some_and(|text| text.trim().is_empty());
            let mut treatments = Vec::new();
            if pair.is_none() {
                if let Some(applied) = scope.transform(*node) {
                    treatments.push(Treatment::Keep {
                        frame: frame_of(applied.value, unit),
                    });
                }
                treatments.extend(
                    offered
                        .iter()
                        .filter(|o| accepts(o, *content) && !taken.iter().any(|t| ptr::eq(*t, **o)))
                        .map(|o| Treatment::Move { to: reference(o) }),
                );
                if let (PlaceholderContent::Title | PlaceholderContent::Text, Some(text)) =
                    (content, &text)
                    && !empty
                {
                    treatments.push(Treatment::Notes {
                        paragraphs: text.split('\n').map(str::to_string).collect(),
                    });
                }
            }
            PlaceholderChange {
                element: element.clone(),
                placeholder: reference(ph),
                holds: *content,
                empty,
                paired: pair.map(reference),
                treatments,
            }
        })
        .collect();
    Ok(LayoutChangePlan {
        slide: slide.to_string(),
        from: from.clone(),
        to: layout.to_string(),
        placeholders,
    })
}

/// The components that write one placeholder type of their own, with that type.
const FIXED_PLACEHOLDERS: &[(&str, &str)] = &[
    ("Title", "title"),
    ("CenteredTitle", "ctrTitle"),
    ("Subtitle", "subTitle"),
    ("DateTime", "dt"),
    ("Footer", "ftr"),
    ("SlideNumber", "sldNum"),
];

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

/// The edits of a layout change: the slide's `layout`, and for each placeholder the plan
/// leaves without a pair the treatment `choices` name for it, its first (keep it where it
/// stands) when they name none. A plan on the layout the slide follows already writes the
/// treatments chosen alone. A placeholder chosen to move to the very one it pairs with, or moved
/// on the layout its slide has, stands where the layout places it: its own `frame` goes. The icon
/// of a `Sound` has no other place than its frame, so it keeps that.
pub fn layout_change_edits(
    tree: &Node,
    plan: &LayoutChangePlan,
    choices: &[LayoutChoice],
) -> Result<Vec<AstEdit>, QueryError> {
    let slide = node_at(tree, &plan.slide).ok_or_else(|| QueryError::NoElement {
        element: plan.slide.clone(),
    })?;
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
        node_at(tree, element)
            .is_some_and(|node| node.component != "Sound" && node.props.contains_key("frame"))
    };
    let unplaced = |element: &str| AstEdit::RemoveProp {
        target: at(element),
        prop: "frame".into(),
    };
    for change in &plan.placeholders {
        let mut chosen = choices.iter().filter(|c| c.element == change.element);
        let to_pair = chosen.any(|c| match &c.treatment {
            Treatment::Move { to } => change.paired.as_ref() == Some(to),
            Treatment::Keep { .. } | Treatment::Notes { .. } => false,
        });
        if to_pair && has_frame(&change.element) {
            edits.push(unplaced(&change.element));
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
        let node = node_at(tree, &change.element).ok_or_else(|| QueryError::NoElement {
            element: change.element.clone(),
        })?;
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
                let idx = to.idx.map(|i| i.to_string());
                if node.props.contains_key("placeholder") {
                    let value = match &idx {
                        Some(i) => format!("{{ type: {:?}, idx: {i} }}", to.type_),
                        None => format!("{{ type: {:?} }}", to.type_),
                    };
                    edits.push(AstEdit::SetProp {
                        target,
                        prop: "placeholder".into(),
                        value,
                    });
                    continue;
                }
                if FIXED_PLACEHOLDERS
                    .iter()
                    .any(|(name, _)| *name == node.component)
                {
                    // A component of the new type writes it, and pairs by type; any other
                    // type is a `Placeholder`'s.
                    let to_tag = FIXED_PLACEHOLDERS
                        .iter()
                        .find(|(_, ty)| *ty == to.type_)
                        .map_or("Placeholder", |(name, _)| *name);
                    edits.push(AstEdit::RenameTag {
                        target: target.clone(),
                        to: to_tag.into(),
                    });
                    if to_tag != "Placeholder" {
                        continue;
                    }
                } else if node.component != "Placeholder" {
                    return Err(QueryError::edit(format!(
                        "{}: <{}> states its placeholder in no prop a move can write",
                        change.element, node.component
                    )));
                }
                edits.push(AstEdit::SetProp {
                    target: target.clone(),
                    prop: "type".into(),
                    value: format!("{:?}", to.type_),
                });
                match idx {
                    Some(i) => edits.push(AstEdit::SetProp {
                        target,
                        prop: "idx".into(),
                        value: i,
                    }),
                    None if node.props.contains_key("idx") => edits.push(AstEdit::RemoveProp {
                        target,
                        prop: "idx".into(),
                    }),
                    None => {}
                }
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
