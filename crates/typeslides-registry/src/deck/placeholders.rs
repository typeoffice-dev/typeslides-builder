//! The placeholders of a slide: the index one an author wrote is built with.

use typecore_registry::layout::{BOX, ElementKind};
use typeslides_model::placeholders::{LayoutSlots, PlaceholderContent, Sought, index};
use typeslides_model::schema::p::PlaceholderType;

use super::*;
use crate::placeholders::PlaceholderForm;

/// What a slide takes of its layout when it is built.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct LayoutGives {
    /// The slide-root container props, the master's merged under the layout's own.
    pub(super) root: BTreeMap<String, Prop>,
    /// The placeholders the slide's go with.
    pub(super) slots: Arc<LayoutSlots>,
}

/// A placeholder among a slide's elements: where it stands, by the indexes of its ancestors and
/// its own, and how it looks for the one of the layout.
struct Found {
    place: Vec<usize>,
    sought: Sought,
}

impl Builder<'_> {
    /// Gives each placeholder an author wrote among `shapes`, the elements of the slide at `slide`,
    /// the index of the one of the layout it goes with ([`LayoutSlots::assign`]), by which
    /// PowerPoint pairs the two. A slide in a module marked imported keeps the indexes its file
    /// has, and so do a placeholder of such a module and one in the schema's own form.
    pub(super) fn pair_with_layout(&self, slide: &Node, slots: &LayoutSlots, shapes: &mut [Child]) {
        if self.writer.profile(slide.source.as_ref()) != Some(Profile::Authored) {
            return;
        }
        let mut found = Vec::new();
        self.find_placeholders(shapes, false, &mut Vec::new(), &mut found);
        let (places, sought): (Vec<_>, Vec<_>) =
            found.into_iter().map(|f| (f.place, f.sought)).unzip();
        let slots = slots.assign(&sought);
        for ((place, sought), slot) in places.iter().zip(&sought).zip(slots) {
            let Some(slot) = slot.filter(|slot| slot.idx != index(sought.idx)) else {
                continue;
            };
            let node = element_at(shapes, place);
            if let Some(Prop::Object(ph)) = node.and_then(|n| n.props.get_mut("placeholder")) {
                match slot.idx {
                    0 => ph.remove("idx"),
                    idx => ph.insert("idx".into(), Prop::Number(idx as f64)),
                };
            }
        }
    }

    /// Adds the placeholders among `children` to `found`, in document order, with those in a `Box`
    /// or a group; `placed` tells whether a `Box` around them places them.
    fn find_placeholders(
        &self,
        children: &[Child],
        placed: bool,
        place: &mut Vec<usize>,
        found: &mut Vec<Found>,
    ) {
        for (at, child) in children.iter().enumerate() {
            let Child::Node(node) = child else { continue };
            place.push(at);
            let kind = boxes::element_kind(self.registry, &node.component);
            if node.component == BOX {
                self.find_placeholders(&node.children, true, place, found);
            } else if kind == Some(ElementKind::Group) {
                self.find_placeholders(&node.children, placed, place, found);
            } else if let Some(stated) = StatedPlaceholder::of(node) {
                let profile = self.writer.profile(node.source.as_ref());
                let ty = stated.placeholder_type();
                found.push(Found {
                    place: place.clone(),
                    sought: Sought {
                        holds: self.placeholder_content(node, kind, &ty),
                        ty,
                        idx: stated.idx,
                        placed: placed || states_box(node),
                        stated: stated.form != PlaceholderForm::Prop
                            || profile != Some(Profile::Authored),
                    },
                });
            }
            place.pop();
        }
    }

    /// What the placeholder `node` of the type `ty` holds: a shape what its type is for, a picture
    /// or a frame what it shows; none for a frame whose graphic is not told apart here.
    fn placeholder_content(
        &self,
        node: &Node,
        kind: Option<ElementKind>,
        ty: &PlaceholderType,
    ) -> Option<PlaceholderContent> {
        match (kind?, node.component.as_str()) {
            (ElementKind::Shape, _) => Some(PlaceholderContent::of(ty)),
            (ElementKind::Picture, _) if shows_media(node) => Some(PlaceholderContent::Other),
            (ElementKind::Picture, _) => Some(PlaceholderContent::Picture),
            (ElementKind::Frame, "Chart" | "ExtendedChart") => Some(PlaceholderContent::Chart),
            (ElementKind::Frame, "SmartArt" | "Diagram") => Some(PlaceholderContent::Diagram),
            (ElementKind::Frame, _) => self.framed_content(node),
            (ElementKind::Connector | ElementKind::Group, _) => Some(PlaceholderContent::Other),
        }
    }

    /// What the graphic frame `node` shows, by the table it holds or the URI it states.
    fn framed_content(&self, node: &Node) -> Option<PlaceholderContent> {
        let table = self.registry.component_name("a:CT_Table");
        let holds_table = node
            .children
            .iter()
            .any(|c| matches!(c, Child::Node(c) if c.component == table));
        if holds_table {
            return Some(PlaceholderContent::Table);
        }
        let Some(Prop::Object(graphic)) = node.props.get("graphic") else {
            return None;
        };
        let Some(Prop::Object(data)) = graphic.get("graphicData") else {
            return None;
        };
        match data.get("uri") {
            Some(Prop::String(uri)) => Some(PlaceholderContent::of_graphic(Some(uri))),
            _ => None,
        }
    }
}

/// Whether `node` states a position and a size of its own.
fn states_box(node: &Node) -> bool {
    let sp_pr = matches!(node.props.get("spPr"), Some(Prop::Object(sp)) if sp.contains_key("xfrm"));
    sp_pr || node.props.contains_key("frame") || node.props.contains_key("xfrm")
}

/// Whether the picture `node` is what a sound or a video is shown as.
fn shows_media(node: &Node) -> bool {
    if ["video", "audio"]
        .iter()
        .any(|k| node.props.contains_key(*k))
    {
        return true;
    }
    let Some(Prop::Object(nv)) = node.props.get("nvPicPr") else {
        return false;
    };
    matches!(nv.get("nvPr"), Some(Prop::Object(pr)) if MEDIA.iter().any(|k| pr.contains_key(*k)))
}

/// The media a picture's non-visual properties state, as the schema names them.
const MEDIA: [&str; 5] = [
    "audioCd",
    "wavAudioFile",
    "audioFile",
    "videoFile",
    "quickTimeFile",
];

/// The element at `place` under `children`, its own to change.
fn element_at<'c>(children: &'c mut [Child], place: &[usize]) -> Option<&'c mut Node> {
    let (at, inside) = place.split_first()?;
    let Child::Node(node) = children.get_mut(*at)? else {
        return None;
    };
    if inside.is_empty() {
        Some(node)
    } else {
        element_at(&mut node.children, inside)
    }
}
