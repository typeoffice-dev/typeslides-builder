//! What the slides under a kit's master do not take from the kit
//! (`docs/design/component-model.md`, 「키트」): the calls of components the kit has no design of,
//! and the literal colors its theme does not carry.
//!
//! One edit: [`KitsLeft::read`] reads the slides an edit changed. A slide whose node is the very
//! node of the last reading keeps what was read of it, as long as the deck holds the same
//! designs. What stays with the deck's size is a walk of its slides.
//! [`KitsLeft::read_stepping`] is the same reading for an owner that runs it a step at a time.
//!
//! Bound: one entry for each slide of the last reading that ended which stands under a kit's
//! master, and of the readings let go since.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use typecore_doc::{Built, Files};
use typecore_registry::node::ElementPath;
use typecore_registry::steps::{block_on, yield_now};
use typecore_registry::{Child, Node, Prop, Shared};
use typeslides_registry::Registry;
use typeslides_registry::contract::{DESIGN_PROP, DeckComponents};
use typeslides_registry::kits::KitPins;

use super::plan::{LiteralColor, calls_in, colors_in, slides_of};
use super::{kit_of, presentation_children};

/// A call on a slide of a kit's master whose component the kit has no design of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallLeft {
    /// The slide it stands on, by its place in the deck from 0.
    pub slide: usize,
    pub element: ElementPath,
    /// The contract it calls.
    pub component: String,
}

/// A literal color on a slide of a kit's master.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorLeft {
    /// The slide it stands on, by its place in the deck from 0.
    pub slide: usize,
    /// The element that writes it.
    pub element: ElementPath,
    pub color: LiteralColor,
}

/// What the slides on the master of one kit do not take from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitLeft {
    pub kit: String,
    /// The version of the deck's copy, where its config records it.
    pub version: Option<u32>,
    /// The slides on its master, by their places in the deck from 0.
    pub slides: BTreeSet<usize>,
    /// One for each call the deck writes, however many slides it is drawn on.
    pub calls: Vec<CallLeft>,
    pub colors: Vec<ColorLeft>,
}

/// Where an element is written: its module, line and column.
type At = (String, u32, u32);

/// What was read of one slide.
#[derive(Debug, Default)]
struct SlideLeft {
    /// Where each call is written, its element and its component.
    calls: Vec<(At, ElementPath, String)>,
    /// Each literal color with the element that writes it.
    colors: Vec<(ElementPath, LiteralColor)>,
}

/// One slide as the last reading read it.
#[derive(Debug)]
struct SlideRead {
    /// The slide, held so that its pointer names no other while it is kept.
    slide: Shared,
    kit: String,
    left: Arc<SlideLeft>,
    /// The reading that last read it or took it as it was read.
    seen: u64,
}

/// The designs a deck holds for the components it calls: a call of one the kit draws is not
/// left, nor is one drawn by a design of the deck's own.
#[derive(Debug, Default, PartialEq, Eq)]
struct Designs {
    /// Each kit and the components it has a design of.
    kits: BTreeSet<(String, String)>,
    /// Each component and the designs of it the deck declares itself.
    own: BTreeSet<(String, String)>,
}

impl Designs {
    fn of(components: &DeckComponents) -> Self {
        let mut designs = Designs::default();
        for component in components.iter() {
            for (id, design) in &component.designs {
                match &design.kit {
                    Some(kit) => designs.kits.insert((kit.clone(), component.tag.clone())),
                    None => designs.own.insert((component.tag.clone(), id.clone())),
                };
            }
        }
        designs
    }

    fn draws(&self, kit: &str, component: &str) -> bool {
        self.kits.contains(&(kit.to_owned(), component.to_owned()))
    }

    fn declares(&self, component: &str, design: &str) -> bool {
        self.own
            .contains(&(component.to_owned(), design.to_owned()))
    }
}

/// What the kits applied to a deck leave, kept from one reading to the next.
#[derive(Debug, Default)]
pub struct KitsLeft {
    designs: Designs,
    /// The slides read, by the pointer of their node.
    slides: HashMap<usize, SlideRead>,
    /// The number of the reading running or last run.
    reading: u64,
    /// How many slides were read rather than kept, over every reading.
    read: usize,
}

impl KitsLeft {
    /// What each kit whose master a slide of the deck stands on leaves on its slides, the kit of
    /// the first such slide first. The deck is `files`, evaluated to `tree` and built as
    /// `built`.
    pub fn read(
        &mut self,
        registry: &Registry,
        files: &Files,
        tree: &Node,
        built: &Built,
    ) -> Vec<KitLeft> {
        block_on(self.read_stepping(registry, files, tree, built))
    }

    /// [`read`](Self::read) run in steps: yields after each slide read rather than kept.
    ///
    /// A caller may let the reading go at any yield: the slides read until then are kept.
    pub async fn read_stepping(
        &mut self,
        registry: &Registry,
        files: &Files,
        tree: &Node,
        built: &Built,
    ) -> Vec<KitLeft> {
        let masters: Vec<Option<&str>> = presentation_children(tree)
            .filter(|n| n.component == "Master")
            .map(kit_of)
            .collect();
        if masters.iter().all(Option::is_none) {
            *self = KitsLeft {
                read: self.read,
                ..KitsLeft::default()
            };
            return Vec::new();
        }
        let designs = Designs::of(&DeckComponents::of_files(registry, files));
        if designs != self.designs {
            self.slides.clear();
            self.designs = designs;
        }
        self.reading += 1;
        let reading = self.reading;
        let nodes = slide_nodes(tree);
        let pins = KitPins::of_files(files);
        let mut out: Vec<KitLeft> = Vec::new();
        let mut seen: BTreeSet<At> = BTreeSet::new();
        for (at, slide) in slides_of(built).into_iter().enumerate() {
            let Some(kit) = masters.get(slide.master).copied().flatten() else {
                continue;
            };
            let Some(node) = nodes.get(&slide.element).copied() else {
                continue;
            };
            let key = node.as_ptr() as usize;
            let kept = self.slides.get_mut(&key);
            let kept = kept.filter(|read| Shared::ptr_eq(&read.slide, node) && read.kit == kit);
            let left = match kept {
                Some(read) => {
                    read.seen = reading;
                    Arc::clone(&read.left)
                }
                None => {
                    self.read += 1;
                    let left = Arc::new(self.designs.left(registry, files, node, kit));
                    let read = SlideRead {
                        slide: node.clone(),
                        kit: kit.to_owned(),
                        left: Arc::clone(&left),
                        seen: reading,
                    };
                    self.slides.insert(key, read);
                    yield_now().await;
                    left
                }
            };
            let of = match out.iter().position(|of| of.kit == kit) {
                Some(place) => &mut out[place],
                None => {
                    out.push(KitLeft {
                        kit: kit.to_owned(),
                        version: pins.get(kit),
                        slides: BTreeSet::new(),
                        calls: Vec::new(),
                        colors: Vec::new(),
                    });
                    let last = out.len() - 1;
                    &mut out[last]
                }
            };
            of.slides.insert(at);
            for (written, element, component) in &left.calls {
                if seen.insert(written.clone()) {
                    of.calls.push(CallLeft {
                        slide: at,
                        element: element.clone(),
                        component: component.clone(),
                    });
                }
            }
            of.colors
                .extend(left.colors.iter().map(|(element, color)| ColorLeft {
                    slide: at,
                    element: element.clone(),
                    color: color.clone(),
                }));
        }
        self.slides.retain(|_, read| read.seen == reading);
        out
    }

    /// How many slides were read rather than kept, over every reading.
    #[must_use]
    pub fn slides_read(&self) -> usize {
        self.read
    }
}

impl Designs {
    /// What the slide `node` does not take from `kit`.
    fn left(&self, registry: &Registry, files: &Files, node: &Node, kit: &str) -> SlideLeft {
        let mut calls = Vec::new();
        calls_in(registry, files, node, &mut BTreeSet::new(), &mut calls);
        let mut left = SlideLeft::default();
        colors_in(files, node, &mut |of, color| {
            left.colors.push((of.path.clone(), color));
        });
        for call in calls {
            let (component, design) = match registry.alias(&call.component) {
                Some(alias) => (alias.component.to_owned(), Some(alias.design.to_owned())),
                None => {
                    let design = match call.props.get(DESIGN_PROP) {
                        Some(Prop::String(design)) => Some(design.clone()),
                        _ => None,
                    };
                    let contract = registry.contract(&call.component);
                    let id = contract.map_or(call.component.as_str(), |c| c.id);
                    (id.to_owned(), design)
                }
            };
            let own = design.is_some_and(|design| self.declares(&component, &design));
            if own || self.draws(kit, &component) {
                continue;
            }
            if let Some(at) = &call.source {
                let written = (at.file.clone(), at.line, at.column);
                left.calls.push((written, call.path.clone(), component));
            }
        }
        left
    }
}

/// The slides under `tree` by their element paths.
fn slide_nodes(tree: &Node) -> BTreeMap<String, &Shared> {
    fn walk<'n>(node: &'n Node, out: &mut BTreeMap<String, &'n Shared>) {
        for child in &node.children {
            let Child::Node(child) = child else { continue };
            if child.component == "Slide" {
                out.insert(child.path.to_string(), child);
            } else {
                walk(child, out);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(tree, &mut out);
    out
}
