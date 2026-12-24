//! A new block of a component (`docs/design/component-model.md`, live editing path): the call
//! an insert from a gallery writes, the size it stands at on the slide it goes to, and the
//! props that place it there.
//!
//! The size is measured by building the call alone, as a preview does ([`design_preview`]
//! (crate::design_preview)): nothing of it grows with the deck's slides, and nothing of the
//! deck is built.

use std::collections::BTreeMap;

use typecore_doc::DocumentFaces;
use typecore_lang::QueryError;
use typecore_layout::Frame;
use typecore_registry::{Node, Prop};
use typeslides_registry::Registry;
use typeslides_registry::contract::{ContractRef, DeckComponents, Level, SampleSpec};
use typeslides_registry::variants::{DEFAULT_SLIDE_SIZE, slide_size};

use crate::calls::{Made, NewCall, made};
use crate::designs::Drawn;
use crate::frames::{FRAME, STAGE_INSET_EMU, in_the_corner, preview_frame};
use crate::previews::{SampleDeck, built_alone, stage};

/// EMU in a hundredth of a centimetre, the step a block's place and size are written in.
const STEP: f64 = 3_600.0;

/// How a call says where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Placing {
    /// By its box, `frame`.
    Frame,
    /// By `position` and `inset`, at the size it states and, in a direction it states none, its
    /// content's.
    Inset,
    /// Not at all: a design of the deck that draws at a place of its own, whatever its call
    /// states.
    Own,
}

/// A block to write into a slide.
#[derive(Debug, Clone, PartialEq)]
pub struct NewBlock {
    /// The call, with no place.
    pub call: NewCall,
    /// The size it stands at, EMU.
    pub width: f64,
    pub height: f64,
    placing: Placing,
}

/// `emu` in hundredths of a centimetre.
fn centimetres(steps: f64) -> Prop {
    Prop::String(format!("{}cm", steps / 100.0))
}

/// The box whose top left corner is `(x, y)` and size `(width, height)`, EMU, as `frame` states
/// it: no smaller than it is, so words set in it still fit.
fn frame_prop((x, y): (f64, f64), (width, height): (f64, f64)) -> Prop {
    let at = |emu: f64| centimetres((emu / STEP).round());
    let size = |emu: f64| centimetres((emu / STEP).ceil());
    Prop::Object(BTreeMap::from([
        ("x".to_string(), at(x)),
        ("y".to_string(), at(y)),
        ("width".to_string(), size(width)),
        ("height".to_string(), size(height)),
    ]))
}

/// `call` standing at `at` with the size `size`, as `placing` states it.
fn standing(mut call: Node, placing: Placing, at: (f64, f64), size: (f64, f64)) -> Node {
    match placing {
        Placing::Frame => {
            call.props.remove("width");
            call.props.remove("height");
            call.props.insert(FRAME.into(), frame_prop(at, size));
        }
        Placing::Inset => {
            let steps = |emu: f64| (emu / STEP).round() / 100.0;
            let inset = format!("{}cm auto auto {}cm", steps(at.1), steps(at.0));
            call.props
                .insert("position".into(), Prop::String("absolute".into()));
            call.props.insert("inset".into(), Prop::String(inset));
        }
        Placing::Own => {}
    }
    call
}

impl NewBlock {
    /// The call standing with its top left corner at `(x, y)` on its slide, EMU.
    pub fn at(&self, x: f64, y: f64) -> Node {
        standing(
            self.call.call.clone(),
            self.placing,
            (x, y),
            (self.width, self.height),
        )
    }

    /// The call as an item of a layout, which gives it its place: at the size it states and, in
    /// a direction it states none, its content's.
    pub fn item(&self) -> Node {
        self.call.call.clone()
    }
}

/// How a call of `component` drawn by `by` says where it stands, before anything is drawn: a
/// component whose contract has a `frame` by it, and so a tree design of the deck, whose
/// function is handed one; every other by `inset`.
fn placing(
    registry: &Registry,
    components: &DeckComponents,
    component: &str,
    by: &Drawn<'_>,
) -> Placing {
    let states_a_frame = match components.contract_of(registry, component) {
        Some(ContractRef::Library(c)) => c.settings.iter().any(|s| s.name == FRAME),
        Some(ContractRef::Deck(c)) => c.setting(FRAME).is_some(),
        None => false,
    };
    let drawn_by_the_deck = match by {
        Drawn::Library(_) => false,
        Drawn::Deck { tag, id } => components
            .drawing(registry, tag, id)
            .and_then(Result::ok)
            .is_some_and(|d| d.record.is_some()),
    };
    match states_a_frame || drawn_by_the_deck {
        true => Placing::Frame,
        false => Placing::Inset,
    }
}

/// The block an insert of `design` of `component` writes: the call [`new_call`](crate::new_call)
/// makes of `sample` and `settings`, at the size it stands at on a slide of the layout
/// `layout`. A size its contract's insert states is that, any other its content's, and none
/// passes the slide less its margin.
pub fn new_block(
    registry: &Registry,
    deck: &SampleDeck<'_>,
    (component, design): (&str, &str),
    sample: &SampleSpec,
    settings: &BTreeMap<String, Prop>,
    layout: Option<&str>,
) -> Result<NewBlock, QueryError> {
    let components = DeckComponents::of_files(registry, deck.files);
    let level = components
        .contract_of(registry, component)
        .map(|c| c.level());
    if level == Some(Level::Slide) {
        return Err(QueryError::edit(format!(
            "{component} fills a slide of its own: it is no block of one"
        )));
    }
    let made = made(
        registry,
        &components,
        deck,
        (component, design),
        sample,
        settings,
    )?;
    let stage = stage(deck.tree, layout)?;
    let room = slide_size(deck.tree).unwrap_or(DEFAULT_SLIDE_SIZE);
    let mut faces = DocumentFaces::default();
    let mut drawn = |call: Node| -> Result<Option<Frame>, QueryError> {
        let slide = Node::new("Slide").prop("showMasterSp", Prop::Bool(false));
        let built = built_alone(&stage, deck, slide.child(call), &made, &mut faces)?;
        Ok(preview_frame(&built))
    };
    let corner = in_the_corner(made.evaluated(registry, made.call.clone())?, room);
    let natural = drawn(corner)?
        .ok_or_else(|| QueryError::edit(format!("{component} {design} draws nothing to place")))?;
    let within = |size: i64, side: f64| (size as f64).min(side - 2.0 * STAGE_INSET_EMU).max(STEP);
    let size = (within(natural.cx, room.0), within(natural.cy, room.1));
    let mut placing = placing(registry, &components, component, &made.by);
    if placing == Placing::Frame && matches!(made.by, Drawn::Deck { .. }) {
        // A design of the deck may leave out the box its call states and draw at its own.
        let corner = (STAGE_INSET_EMU, STAGE_INSET_EMU);
        let framed = standing(made.call.clone(), placing, corner, size);
        let at = drawn(made.evaluated(registry, framed)?)?;
        let stands = at.is_some_and(|f| {
            (f.x as f64 - corner.0).abs() < STEP && (f.y as f64 - corner.1).abs() < STEP
        });
        if !stands {
            placing = Placing::Own;
        }
    }
    let Made { call, pins, .. } = made;
    Ok(NewBlock {
        call: NewCall { call, pins },
        width: size.0,
        height: size.1,
        placing,
    })
}
