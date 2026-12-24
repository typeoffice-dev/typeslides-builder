//! What puts an element or a slide of a deck back as another build had it
//! (`docs/design/deck-inputs.md`, 「되돌리기와 되살리기」).
//!
//! Two builds' elements are compared by what their JSX states, as evaluated: a value of a prop,
//! a text, what stands between the tags. Each value one of them has otherwise, or has alone, is
//! one [`ValueChange`] with what writes the other build's value back: the JSX of the element as
//! that build wrote it, or the literal the value was read from. It changes that value alone, so
//! the changes of an element are made together as one ([`ElementChanges::back`]). What the
//! sources do not state is told with where it comes from and has nothing to put it back: a
//! computed value, a data read, a place the layout gives.
//!
//! An element the deck no longer has comes back with its JSX as the other build wrote it, where
//! every name that JSX reads is still bound to the same or can be imported as it was, and
//! otherwise with the JSX of what it evaluated to ([`revival`]); a slide comes back into the
//! slide list the same way ([`slide_revival`]).
//!
//! Which elements of a slide two builds have otherwise, as a person tells them apart, is
//! [`written_changes`]; what the slide has otherwise beside them is [`slide_changes`].

mod deck;
mod jsx;
mod patches;
mod place;
mod slides;
mod values;
mod written;

use std::collections::BTreeSet;

use typecore_author::edit::Patch;
use typecore_doc::{Difference, Files, ValueOrigin};
use typecore_registry::{Child, Node, Prop, SourceEdit};
use typeslides_doc::{
    DeckModel, ElementDiff, ElementName, EmuBox, FieldChange, SlideDiff, computed_frames,
    element_frame,
};

use crate::build_diff::BuildSources;
use patches::{Move, together};
use place::{come_back, lost, moved_back, taken_out};
use slides::{Slides, index, nodes};
use values::{Back, Pair, plain_text};

pub use deck::slide_revival;
pub use place::{Revival, revival, slide_restore};
pub use written::{WrittenChange, WrittenElement, written_changes};

/// The source edits that put something back as another build had it, made together as one
/// change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PutBack {
    /// One edit for each file.
    pub edits: Vec<SourceEdit>,
    /// The files of the other build that what comes back shows or reads and the deck no longer
    /// has, by document path: they come back with it.
    pub files: BTreeSet<String>,
}

/// One value of an element two builds have otherwise.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueChange {
    /// The node that holds it, by its element path in the deck now: the element, or a
    /// paragraph, run or cell written inside it. One the deck no longer has is named by the
    /// path it had, in what holds it now.
    pub node: String,
    /// The component of that node.
    pub component: String,
    /// What stands between that node's tags now, where it is written inside the element: what
    /// tells one of several paragraphs or runs from the others.
    pub within: Option<String>,
    /// The prop's name, then the keys of objects and the indexes of lists inside its value;
    /// `children` for what stands between the node's tags, with the index of one text among
    /// them; empty for the node itself, written as another component, or one only one of the
    /// builds has.
    pub path: Vec<String>,
    /// The value the other build has; none where it has none. What stands between the tags is
    /// its text, another component its name, a node only that build has the text it holds.
    pub then: Option<Prop>,
    /// The value the deck has now; none where it has none.
    pub now: Option<Prop>,
    /// The value of the whole prop there and now, which `path` may go inside of.
    pub prop: (Option<Prop>, Option<Prop>),
    /// Where the value the deck has now comes from; `Unsupported` for one nothing wrote.
    pub origin: ValueOrigin,
    /// How many places of the deck change with it when it is put back.
    pub places: usize,
    /// What gives the element the other build's value; none where the sources do not state it.
    pub back: Option<PutBack>,
    patches: Vec<Patch>,
}

/// An element that stands elsewhere among those beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct OrderChange {
    /// Its index among the elements beside it in the other build.
    pub then: usize,
    /// Its index there now.
    pub now: usize,
    /// What moves it back; none where its JSX draws others with it.
    pub back: Option<PutBack>,
}

/// What an element of a slide has otherwise than another build, and what puts it back.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementChanges {
    /// The values that differ: the element's own by name, then those of the nodes inside it, in
    /// the order written.
    pub values: Vec<ValueChange>,
    /// Its order among the elements beside it, where that changed.
    pub order: Option<OrderChange>,
    /// Its frame in the other build and now, where a layout or a connector's route gives it and it
    /// changed.
    pub placed: Option<(EmuBox, EmuBox)>,
    /// Whether it differs though its JSX, its order and its frame do not: in what it is drawn
    /// with, such as the version of its component, a file it shows or a number counted.
    pub derived: bool,
    /// What puts back every value and the order, as far as the sources state them; none where
    /// they state none of it.
    pub back: Option<PutBack>,
}

impl ElementChanges {
    /// What puts back the values `chosen` takes of those the sources state, made together as one
    /// change of `files`, the deck's now; none where they state none of them.
    pub fn back_of(&self, files: &Files, chosen: impl Fn(&ValueChange) -> bool) -> Option<PutBack> {
        put_back(
            files,
            self.values.iter().filter(|value| chosen(value)),
            None,
        )
    }
}

/// What the element at the path `element` of the deck `now` has otherwise than in `then`, of the
/// difference `slide` tells from `then` to `now`; none where the slide does not tell it changed.
pub fn element_changes(
    now: &BuildSources<'_>,
    then: &BuildSources<'_>,
    slide: &SlideDiff,
    element: &str,
) -> Option<ElementChanges> {
    // An element a library call expanded to has the call's path, so a call may have several.
    let drawn: Vec<&ElementDiff> = slide
        .changed
        .iter()
        .filter(|changed| changed.after.element.as_deref() == Some(element))
        .collect();
    let slides = Slides::of(now, then, &slide.slide)?;
    let paired = drawn
        .first()
        .and_then(|changed| changed.before.element.as_deref());
    let was = paired.or_else(|| slides.was(element));
    // The shapes of a call that only one of the builds drew.
    let alone = |shapes: &[ElementName], path: &str| {
        let mut paths = shapes.iter().map(|shape| shape.element.as_deref());
        paths.any(|of| of == Some(path))
    };
    let redrawn = was.is_some_and(|was| alone(&slide.added, element) || alone(&slide.removed, was));
    if drawn.is_empty() && !redrawn {
        return None;
    }
    let moved = drawn.iter().find_map(|changed| changed.moved.as_ref());
    let mut values = Vec::new();
    let mut back = None;
    if let Some(here) = slides.element(element)
        && let Some(there) = was.and_then(|path| slides.other(path))
    {
        values = Compared::of(&slides, here, there);
        back = moved.and_then(|_| moved_back(&slides, here, there));
    }
    let whole = put_back(now.files, &values, back.as_ref());
    let placed = placed(&slides, &slide.slide, &drawn);
    let mut fields = drawn.iter().flat_map(|changed| &changed.fields);
    let beyond = |field: &FieldChange| placed.is_none() || !of_frame(&field.difference);
    Some(ElementChanges {
        derived: values.is_empty() && (redrawn || fields.any(beyond)),
        order: moved.map(|moved| OrderChange {
            then: moved.index_before,
            now: moved.index_after,
            back: back
                .as_ref()
                .and_then(|back| put_back(now.files, [], Some(back))),
        }),
        placed,
        values,
        back: whole,
    })
}

/// Whether `field` of a shape is one of its frame: a shape's, a group's, a table's or a chart's.
fn of_frame(field: &Difference) -> bool {
    let mut frames = ["spPr/xfrm", "grpSpPr/xfrm", "xfrm"].into_iter();
    frames.any(|frame| field.path.0.starts_with(frame))
}

/// What the slide itself has otherwise in the deck `now` than in `then`, of the difference
/// `slide` tells from `then` to `now`: its own props, and what it holds and draws no shape for,
/// such as its notes; none where only its elements differ.
pub fn slide_changes(
    now: &BuildSources<'_>,
    then: &BuildSources<'_>,
    slide: &SlideDiff,
) -> Option<ElementChanges> {
    let slides = Slides::of(now, then, &slide.slide)?;
    let values = Compared::of(&slides, slides.here, slides.there);
    if values.is_empty() && slide.fields.is_empty() {
        return None;
    }
    Some(ElementChanges {
        derived: values.is_empty(),
        order: None,
        placed: None,
        back: put_back(now.files, &values, None),
        values,
    })
}

/// What puts `values` back and makes `moved`, as one change of `files`; none where nothing does.
fn put_back<'v>(
    files: &Files,
    values: impl IntoIterator<Item = &'v ValueChange>,
    moved: Option<&Move>,
) -> Option<PutBack> {
    let mut patches = Vec::new();
    let mut shown = BTreeSet::new();
    for value in values {
        patches.extend(value.patches.iter().cloned());
        shown.extend(
            value
                .back
                .iter()
                .flat_map(|back| back.files.iter().cloned()),
        );
    }
    let edits = together(files, patches, moved);
    (!edits.is_empty()).then_some(PutBack {
        edits,
        files: shown,
    })
}

/// The box around what a layout or a connector's route places of `drawn` in the other build and
/// now, where it changed.
fn placed(slides: &Slides<'_>, slide: &str, drawn: &[&ElementDiff]) -> Option<(EmuBox, EmuBox)> {
    let (now, then) = (slides.now.built, slides.then.built);
    let (i, j) = (index(then, slide)?, index(now, slide)?);
    let laid = computed_frames(now, j);
    let mut around: Option<(EmuBox, EmuBox)> = None;
    for changed in drawn
        .iter()
        .filter(|changed| laid.contains(&changed.after.location))
    {
        let before = element_frame(DeckModel::of(then), i, &changed.before.location)?;
        let after = element_frame(DeckModel::of(now), j, &changed.after.location)?;
        around = Some(match around {
            Some((a, b)) => (joined(&a, &before), joined(&b, &after)),
            None => (before, after),
        });
    }
    around.filter(|(before, after)| before != after)
}

/// The box around two boxes.
fn joined(a: &EmuBox, b: &EmuBox) -> EmuBox {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    EmuBox {
        x,
        y,
        w: (a.x + a.w).max(b.x + b.w) - x,
        h: (a.y + a.h).max(b.y + b.h) - y,
    }
}

/// An element of two builds being compared. One of the slide's elements inside it, a member of a
/// group, is compared as itself.
struct Compared<'s> {
    slides: &'s Slides<'s>,
    /// The element in the deck now.
    element: &'s Node,
    /// Each value that differs.
    changes: Vec<ValueChange>,
}

impl<'s> Compared<'s> {
    /// Each value `element` of the deck now, a node of the slide `slides`, has otherwise than
    /// `there` of the other build.
    fn of(slides: &'s Slides<'s>, element: &'s Node, there: &'s Node) -> Vec<ValueChange> {
        let mut compared = Compared {
            slides,
            element,
            changes: Vec::new(),
        };
        compared.node(element, there);
        compared.changes
    }

    /// Tells the value at `path` of `node` changed, one of the prop that was and is `prop`, with
    /// what puts it back.
    fn tell(
        &mut self,
        node: &Node,
        path: Vec<String>,
        (now, then): (Option<Prop>, Option<Prop>),
        prop: (Option<Prop>, Option<Prop>),
        back: Back,
    ) {
        let (files, others) = (self.slides.now.files, self.slides.then.files);
        let edits = together(files, back.patches.clone(), None);
        let put = (!edits.is_empty()).then(|| PutBack {
            edits,
            files: then
                .iter()
                .flat_map(|then| lost(files, others, then))
                .collect(),
        });
        self.changes.push(ValueChange {
            node: node.path.to_string(),
            component: node.component.clone(),
            within: (node.path != self.element.path).then(|| plain_text(node)),
            path,
            then,
            now,
            prop,
            origin: back.origin,
            places: if put.is_some() { back.places } else { 0 },
            back: put,
            patches: back.patches,
        });
    }

    /// [`Compared::tell`] for a value that is no part of another.
    fn whole(
        &mut self,
        node: &Node,
        path: Vec<String>,
        (now, then): (Option<Prop>, Option<Prop>),
        back: Back,
    ) {
        let prop = (then.clone(), now.clone());
        self.tell(node, path, (now, then), prop, back);
    }

    fn node(&mut self, now: &'s Node, then: &'s Node) {
        let pair = Pair::new(self.slides.now, self.slides.then, now, then);
        if now.component != then.component {
            let name = |node: &Node| Some(Prop::String(node.component.clone()));
            let back = pair.replaced();
            return self.whole(now, Vec::new(), (name(now), name(then)), back);
        }
        let names: BTreeSet<&String> = now.props.keys().chain(then.props.keys()).collect();
        for name in names {
            let mut path = vec![name.clone()];
            let (now_value, then_value) = (now.props.get(name), then.props.get(name));
            self.value(&pair, now, &mut path, now_value, then_value);
        }
        self.content(&pair, now, then);
    }

    /// Compares the value at `path` of `node` with the other build's: the entries of two
    /// objects and of two lists of one length by themselves, anything else as a whole.
    fn value(
        &mut self,
        pair: &Pair<'_>,
        node: &Node,
        path: &mut Vec<String>,
        now: Option<&Prop>,
        then: Option<&Prop>,
    ) {
        match (now, then) {
            (now, then) if now == then => {}
            (Some(Prop::Object(now)), Some(Prop::Object(then))) => {
                let keys: BTreeSet<&String> = now.keys().chain(then.keys()).collect();
                for key in keys {
                    path.push(key.clone());
                    self.value(pair, node, path, now.get(key), then.get(key));
                    path.pop();
                }
            }
            (Some(Prop::List(now)), Some(Prop::List(then))) if now.len() == then.len() => {
                for (i, (now, then)) in now.iter().zip(then).enumerate() {
                    path.push(i.to_string());
                    self.value(pair, node, path, Some(now), Some(then));
                    path.pop();
                }
            }
            (now, then) => {
                let back = pair.value(path, now, then);
                let of = |node: &Node| path.first().and_then(|name| node.props.get(name)).cloned();
                let prop = (of(pair.there), of(pair.here));
                self.tell(
                    node,
                    path.clone(),
                    (now.cloned(), then.cloned()),
                    prop,
                    back,
                );
            }
        }
    }

    /// Compares what stands between the tags of two nodes: text with text and node with node
    /// where both write the same nodes in the same order, all of it as one text otherwise.
    fn content(&mut self, pair: &Pair<'_>, now: &'s Node, then: &'s Node) {
        let here = own(now, &self.slides.elements);
        let there = own(then, &self.slides.others);
        let alike = |a: &Child, b: &Child| match (a, b) {
            (Child::Text(_), Child::Text(_)) => true,
            (Child::Node(a), Child::Node(b)) => a.component == b.component && a.key == b.key,
            _ => false,
        };
        let paired = here.len() == there.len()
            && here.iter().zip(&there).all(|((_, a), (_, b))| alike(a, b));
        if !paired {
            if here.len() == now.children.len() && there.len() == then.children.len() {
                let text = |node: &Node| {
                    (!node.children.is_empty()).then(|| Prop::String(plain_text(node)))
                };
                let values = (text(now), text(then));
                self.whole(now, vec!["children".into()], values, pair.content());
            } else {
                // What holds other elements is not written again as a whole: they are compared
                // as themselves, and what stands beside them each alone.
                self.beside(now, &here, &there);
            }
            return;
        }
        for ((i, a), (j, b)) in here.into_iter().zip(there) {
            match (a, b) {
                (Child::Text(a), Child::Text(b)) if a != b => {
                    let path = vec!["children".to_string(), i.to_string()];
                    let values = (Some(Prop::String(a.clone())), Some(Prop::String(b.clone())));
                    self.whole(now, path, values, pair.text(i, j, b));
                }
                (Child::Node(a), Child::Node(b)) => self.node(a, b),
                _ => {}
            }
        }
    }

    /// Compares the nodes `here` and `there` that stand in `around` beside elements of the
    /// slide: those both builds have with one another, the others each alone. A box that holds
    /// elements comes and goes with them.
    fn beside(
        &mut self,
        around: &'s Node,
        here: &[(usize, &'s Child)],
        there: &[(usize, &'s Child)],
    ) {
        fn of<'n>(children: &[(usize, &'n Child)]) -> Vec<&'n Node> {
            let children = children.iter();
            children
                .filter_map(|(_, child)| match child {
                    Child::Node(node) => Some(&**node),
                    Child::Text(_) => None,
                })
                .collect()
        }
        let mut gone = of(there);
        for node in of(here) {
            let same = |other: &&Node| other.component == node.component && other.key == node.key;
            if let Some(at) = gone.iter().position(same) {
                self.node(node, gone.remove(at));
            } else if !holds_one(node, &self.slides.elements) {
                let patches = taken_out(self.slides, around, node).into_iter().collect();
                self.alone(node, (Some(node), None), (patches, BTreeSet::new()));
            }
        }
        for node in gone {
            if !holds_one(node, &self.slides.others) {
                let back = come_back(self.slides, node).unwrap_or_default();
                self.alone(node, (None, Some(node)), back);
            }
        }
    }

    /// Tells `node`, which one of the builds alone has, with the patches that take it out or
    /// write it again and the files that come back with it.
    fn alone(
        &mut self,
        node: &Node,
        (now, then): (Option<&Node>, Option<&Node>),
        (patches, files): (Vec<Patch>, BTreeSet<String>),
    ) {
        let text = |node: Option<&Node>| node.map(|node| Prop::String(plain_text(node)));
        let edits = together(self.slides.now.files, patches.clone(), None);
        let stated = !edits.is_empty();
        self.changes.push(ValueChange {
            node: node.path.to_string(),
            component: node.component.clone(),
            within: None,
            path: Vec::new(),
            then: text(then),
            now: text(now),
            prop: (text(then), text(now)),
            origin: ValueOrigin::Computed,
            places: usize::from(stated),
            back: stated.then_some(PutBack { edits, files }),
            patches,
        });
    }
}

/// Whether `node` holds one of the slide's `elements`.
fn holds_one(node: &Node, elements: &BTreeSet<String>) -> bool {
    nodes(node)
        .any(|child| elements.contains(&child.path.to_string()) || holds_one(child, elements))
}

/// What stands between the tags of `node`, with the index of each, but for the slide's
/// `elements`.
fn own<'n>(node: &'n Node, elements: &BTreeSet<String>) -> Vec<(usize, &'n Child)> {
    let children = node.children.iter().enumerate();
    children
        .filter(|(_, child)| match child {
            Child::Node(node) => !elements.contains(&node.path.to_string()),
            Child::Text(_) => true,
        })
        .collect()
}
