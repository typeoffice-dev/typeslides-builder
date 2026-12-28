//! Where calls stand (`docs/design/component-model.md`, live editing path): the frame the
//! deck's layout gives what a call draws ([`call_frame`]), the call of a preview put on its
//! stage, and the frame the block of a preview stands in there ([`preview_frame`]).
//!
//! Live editing: [`call_frame`] reads the layout plan of the one slide the call stands on.

use std::collections::{BTreeMap, BTreeSet};

use typecore_doc::Built;
use typecore_layout::{Frame, NodeKind};
use typecore_model::element::OwnFrame;
use typecore_registry::layout::{ITEM_PROPS, PlanKey, PlanNode, is_item_prop};
use typecore_registry::node::ElementPath;
use typecore_registry::{Child, Node, Prop, Source};
use typeslides_doc::{DeckModel, computed_frames};
use typeslides_model::element::presentation;
use typeslides_model::schema::p;
use typeslides_registry::kinds::SLIDE;
use typeslides_registry::layout::PartRef;

/// The margin of the stage a sample call stands on, from every edge of the slide.
const STAGE_INSET: &str = "2cm";

/// [`STAGE_INSET`] in EMU.
pub(crate) const STAGE_INSET_EMU: f64 = 720_000.0;

/// The prop a call states its box in.
pub(crate) const FRAME: &str = "frame";

/// The element children of `node`.
pub(crate) fn nodes(node: &Node) -> impl Iterator<Item = &Node> {
    node.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    })
}

/// `node` with each of `props` laid over its own.
fn stating<const N: usize>(mut node: Node, props: [(&str, String); N]) -> Node {
    for (name, value) in props {
        node.props.insert(name.into(), Prop::String(value));
    }
    node
}

/// `call` on a stage that fills the slide but for its margin.
pub(crate) fn on_stage(mut call: Node) -> Node {
    call.props.remove(FRAME);
    stating(
        call,
        [
            ("position", "absolute".into()),
            ("inset", STAGE_INSET.into()),
        ],
    )
}

/// `call` in the corner of a stage of the slide size `slide`, at the size it states and, in a
/// direction it states none, its content's, and never past the stage's margin.
pub(crate) fn in_the_corner(call: Node, (width, height): (f64, f64)) -> Node {
    let room = |side: f64| format!("{:.0}emu", (side - 2.0 * STAGE_INSET_EMU).max(0.0));
    stating(
        on_stage(call),
        [
            ("inset", format!("{STAGE_INSET} auto auto {STAGE_INSET}")),
            ("maxWidth", room(width)),
            ("maxHeight", room(height)),
        ],
    )
}

/// `call`, which states its place [`in_the_corner`] and is drawn by a function that reads none of
/// it, in a box of one cell that stands there: as long as the call states and, in a direction it
/// states none, as its content.
pub(crate) fn boxed(call: Node) -> Node {
    let mut cell = Node::new("Box");
    let place = call.props.iter().filter(|(name, _)| is_item_prop(name));
    let place = place.map(|(name, value)| (name.clone(), value.clone()));
    cell.props.extend(place);
    let fills = Fills {
        width: call.props.contains_key("width"),
        height: call.props.contains_key("height"),
    };
    in_a_cell(cell, call, fills)
}

/// The sides of the box its block stands in that a call is drawn to fill; along any other it is
/// as long as its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fills {
    pub(crate) width: bool,
    pub(crate) height: bool,
}

impl Fills {
    /// The whole box.
    pub(crate) const BOX: Fills = Fills {
        width: true,
        height: true,
    };

    /// `node` as long as `frame` along the sides filled.
    fn sized(self, node: Node, frame: &Frame) -> Node {
        let sides = [
            ("width", self.width, frame.cx),
            ("height", self.height, frame.cy),
        ];
        let filled = sides.into_iter().filter(|(_, fills, _)| *fills);
        filled.fold(node, |node, (side, _, emu)| {
            stating(node, [(side, format!("{emu}emu"))])
        })
    }
}

/// `call` as it stands in a [`framed`] box at `frame`: filling it by `fills`, with none of what
/// it states of its place in the deck's own layout.
pub(crate) fn filling(mut call: Node, frame: &Frame, fills: Fills) -> Node {
    call.props.remove(FRAME);
    for name in ITEM_PROPS {
        call.props.remove(*name);
    }
    let call = fills.sized(call, frame);
    if fills != Fills::BOX {
        return call;
    }
    stating(
        call,
        [
            ("position", "absolute".into()),
            ("inset", "0 auto auto 0".into()),
        ],
    )
}

/// `drawn`, what a call [`filling`] `frame` stands as, at `frame` of a stage. A block as wide as
/// its content stands there itself, as one placed by itself does in the deck: in a box the
/// layout measures it by its max-content width, which counts the least width of an item with a
/// negative margin without that margin, so it would stand wider than on the slide. Any other
/// stands in a box of one cell as long as the frame along the sides filled, so a design whose
/// function reads nothing of its call's place fills them too, as an item stretched in the
/// deck's layout does.
pub(crate) fn framed(drawn: Node, frame: &Frame, fills: Fills) -> Node {
    let at_frame = |node: Node| {
        let corner = format!("{}emu auto auto {}emu", frame.y, frame.x);
        stating(node, [("position", "absolute".into()), ("inset", corner)])
    };
    if !fills.width {
        return at_frame(fills.sized(drawn, frame));
    }
    let cell = fills.sized(at_frame(Node::new("Box")), frame);
    in_a_cell(cell, drawn, fills)
}

/// The box `cell` with `item` in the one cell it has, which is as long as the box along the sides
/// `fills` names and as its item along any other.
fn in_a_cell(cell: Node, item: Node, fills: Fills) -> Node {
    let cell = stating(cell, [("display", "grid".into())]);
    let tracks = [
        ("gridTemplateColumns", fills.width),
        ("gridTemplateRows", fills.height),
    ];
    let filled = tracks.into_iter().filter(|(_, fills)| *fills);
    let cell = filled.fold(cell, |cell, (track, _)| {
        stating(cell, [(track, "100%".into())])
    });
    cell.child(item)
}

/// The frame around `frames`; `None` for none.
fn around(frames: impl IntoIterator<Item = Frame>) -> Option<Frame> {
    frames.into_iter().reduce(|a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Frame {
            x,
            y,
            cx: (a.x + a.cx).max(b.x + b.cx) - x,
            cy: (a.y + a.cy).max(b.y + b.cy) - y,
        }
    })
}

/// The frame `entry` of a slide's shape tree states of its own.
fn stated(entry: &p::GroupShapeChoiceChoice) -> Option<Frame> {
    let view = match entry {
        p::GroupShapeChoiceChoice::Sp(shape) => presentation::shape_view(shape),
        p::GroupShapeChoiceChoice::Pic(picture) => presentation::picture_view(picture),
        p::GroupShapeChoiceChoice::CxnSp(connector) => presentation::connector_view(connector),
        p::GroupShapeChoiceChoice::GraphicFrame(frame) => presentation::frame_view(frame),
        p::GroupShapeChoiceChoice::GrpSp(group) => presentation::group_view(group),
        p::GroupShapeChoiceChoice::ContentPart(_) | p::GroupShapeChoiceChoice::ContentPart14(_) => {
            return None;
        }
    };
    let (at, size) = match view.frame? {
        OwnFrame::Transform(xfrm) => (xfrm.off.as_deref()?, xfrm.ext.as_deref()?),
        OwnFrame::Group(xfrm) => (xfrm.off.as_deref()?, xfrm.ext.as_deref()?),
    };
    Some(Frame {
        x: at.x?.0,
        y: at.y?.0,
        cx: size.cx?.0,
        cy: size.cy?.0,
    })
}

/// Where the block of a preview stands on its slide, which holds its one call: the frame
/// around the boxes and elements the slide's layout placed and the elements that state where
/// they stand themselves. `None` for a call that draws nothing. A slide pattern fills its
/// slide, whatever this answers for it.
#[must_use]
pub fn preview_frame(built: &Built) -> Option<Frame> {
    let model = DeckModel::of(built);
    let slide = model.deck.slides.len().checked_sub(1)?;
    let part = PartRef::Slide(slide);
    let laid = model.layout.parts.iter().find(|p| p.part == part);
    let boxes = laid.into_iter().flat_map(|p| {
        let root = p.laid.nodes.get(&p.laid.root);
        let children = root.into_iter().flat_map(|root| &root.children);
        children.filter_map(|key| p.laid.frames.get(key).copied())
    });
    let placed = computed_frames(built, slide);
    let shapes = model.deck.slides[slide].slide.c_sld.as_deref();
    let shapes = shapes.and_then(|c| c.sp_tree.as_deref());
    let own = shapes
        .into_iter()
        .flat_map(|tree| tree.choice.iter().enumerate())
        .filter(|(i, _)| !placed.iter().any(|at| at.first() == Some(i)))
        .filter_map(|(_, entry)| stated(entry));
    around(boxes.chain(own))
}

/// The elements of `tree` the element at `path` stands in, the outermost first.
pub(crate) fn standing_in<'t>(tree: &'t Node, path: &ElementPath) -> Vec<&'t Node> {
    let mut out = Vec::new();
    let mut at = Some(tree);
    while let Some(node) = at.filter(|n| n.path.0.len() < path.0.len()) {
        out.push(node);
        at = nodes(node).find(|n| path.0.starts_with(&n.path.0));
    }
    out
}

/// What one call drew, as its slide's layout plan names it.
struct OfCall<'t> {
    /// Where its elements stand in the slide's shape tree.
    places: BTreeSet<&'t [usize]>,
    /// The sources of the elements the call stands in, whose boxes are not its own.
    around: Vec<Option<&'t Source>>,
}

impl OfCall<'_> {
    /// Whether an element of the call stands at or under `node`.
    fn holds(&self, node: &PlanNode) -> bool {
        match &node.kind {
            NodeKind::Leaf(element) => self.places.contains(element.location.as_slice()),
            NodeKind::Container(children) => children.iter().any(|c| self.holds(c)),
        }
    }

    /// Adds the outermost boxes and elements at or under `node` that the call made to `out`.
    fn outermost<'p>(&self, node: &'p PlanNode, out: &mut Vec<&'p PlanKey>) {
        if !self.holds(node) {
            return;
        }
        match &node.kind {
            NodeKind::Container(children) if self.around.contains(&node.key.source.as_ref()) => {
                children.iter().for_each(|c| self.outermost(c, out));
            }
            _ => out.push(&node.key),
        }
    }
}

/// The frame the layout of the slide at `slide` of `built` gives what the call at `call` of
/// `tree`, the deck evaluated, draws: around the outermost boxes and elements the call made.
/// `None` where the layout places nothing of it: for a call that draws nothing, and for one
/// whose elements state where they stand themselves.
#[must_use]
pub fn call_frame(built: &Built, slide: usize, tree: &Node, call: &ElementPath) -> Option<Frame> {
    let key = &built.parts.get(slide)?.key;
    let plan = built.plan.part(built.parts.order(), SLIDE, key)?;
    let parts = &DeckModel::of(built).layout.parts;
    let laid = &parts.iter().find(|p| p.part == PartRef::Slide(slide))?.laid;
    let sites = built.sites.unit_run(slide).iter();
    let own = sites.filter(|s| s.of(SLIDE, key)).filter(|s| {
        let element = s.site.element.as_ref();
        element.is_some_and(|e| e.path.0.starts_with(&call.0))
    });
    let of_call = OfCall {
        places: own.map(|s| s.location.as_slice()).collect(),
        around: standing_in(tree, call)
            .into_iter()
            .map(|n| n.source.as_ref())
            .collect(),
    };
    let mut made = Vec::new();
    of_call.outermost(&plan.root, &mut made);
    around(
        made.into_iter()
            .filter_map(|key| laid.frames.get(key).copied()),
    )
}

/// A slide whose shapes look as those on `slide` do: it stands before its background, maps its
/// colors and states its theme as `slide` does, and holds nothing of it.
pub(crate) fn dressed_as(slide: &Node) -> Node {
    let mut out = Node::new("Slide");
    for name in ["background", "clrMapOvr"] {
        if let Some(value) = slide.props.get(name) {
            out.props.insert(name.into(), value.clone());
        }
    }
    if let Some(Prop::Object(data)) = slide.props.get("cSld")
        && let Some(background) = data.get("bg")
    {
        let data = BTreeMap::from([("bg".to_string(), background.clone())]);
        out.props.insert("cSld".into(), Prop::Object(data));
    }
    let theme = slide.children.iter().filter(|c| match c {
        Child::Node(n) => n.component == "ThemeOverride",
        Child::Text(_) => false,
    });
    out.children = theme.cloned().collect::<Vec<_>>().into();
    out
}
