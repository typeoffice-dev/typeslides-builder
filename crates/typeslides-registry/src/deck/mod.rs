//! The structure components to the parts of a [`Deck`].
//!
//! `Presentation` holds the masters, the notes master and the slides, directly or in
//! `Section`s. A `Master` holds one `Theme`, its `Layout`s and its shapes; a `Layout` and a
//! `Slide` hold shapes, and a slide may hold `Notes`. Shapes go into the part's shape
//! tree; `cSld` props (`name`, `bg`) go on the common slide data around it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use imbl::OrdMap;

use typecore_layout::{LayoutNode, NodeKind};
use typecore_model::assets::{AssetError, DocumentFiles, FileBytes};
use typecore_model::geometry::preset;
use typecore_model::held::Held;
use typecore_model::ids::guid;
use typecore_model::parts::{Chart, ChartDrawing, Diagram, ExtendedChart, ThemeOverride, Workbook};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};
use typecore_model::schema::{a, c, cdr, cs, dgm, dsp, thm15};
use typecore_ooxml::value::Emu;
use typecore_ooxml::{Bound, Element};
use typeslides_model::deck::{
    CustomXmlItem, Deck, DocumentFile, HandoutMaster, Layout, Master, Notes, NotesMaster,
    PackageKind, PreservedPart, PreservedRel, Section, Slide,
};
use typeslides_model::schema::{p, p188};

use crate::Registry;
use crate::boxes;
use crate::builds;
use crate::convenience;
use crate::layout::PartRef;
use crate::media_timing::add_media_timing;
use crate::meta::{Accept, ChildRule, Slot};
use crate::print::{MANIFEST, hex_sha256};
use crate::variants;
// The presentation's boxes module (the rules of its parts) and the core's (the walk) share a
// name.
use typecore_registry::boxes::{self as box_walk, BoxRules};
use typecore_registry::diagnostic::{Code, Diagnostic, Problem, Site, nearest};
use typecore_registry::layout::{
    FreeEnds, LayoutPlan, PartPlan, PlanArea, PlanKey, PlanNode, PlanStyle, is_container_prop,
};
use typecore_registry::node::{Child, Node, Prop, Source, object};
use typecore_registry::part::PartId;
use typecore_registry::profile::{Profile, ProfileRules, Profiles};
use typecore_registry::rels;
use typecore_registry::sites::{ShapeSite, Sites};
use typecore_registry::smartart;
use typecore_registry::units;
use typecore_registry::workbook;
use typecore_registry::write::{
    ALTERNATE_CONTENT, CHOICE, FALLBACK, Writer, prop_names, variant_prop,
};

mod alone;
mod authors;
pub(crate) use authors::AuthorIndex;
use authors::ListedAuthors;
mod auxiliary;
mod build;
mod chart_parts;
mod checks;
mod comments;
use comments::AuthorCall;
pub(crate) use comments::{COMPLETE, is_braced_guid};
mod corrected;
mod graphics;
mod index;
mod memo;
pub(crate) mod narration;
mod ole;
mod parts;
pub(crate) mod resite;
mod shapes;
mod sound;

pub use alone::SlideAlone;
pub use build::*;
pub use index::{
    part_at, part_id, part_keyed, part_sites, shape_at, sited_parts, states_page_master,
    written_at, written_through,
};
pub use memo::SlideMemo;
pub use memo::patch::{DeckPatch, LastBuild, PatchKept, patch_deck_stepping};
use memo::{Counts, DeckReads, Slides, StatedLanguage};
pub(crate) use shapes::default_shape_tree;

mod extended_chart;

/// The color map a master takes when its source gives none: the one PowerPoint writes
/// for a new presentation.
fn default_color_map() -> Prop {
    object([
        ("bg1", "lt1".into()),
        ("tx1", "dk1".into()),
        ("bg2", "lt2".into()),
        ("tx2", "dk2".into()),
        ("accent1", "accent1".into()),
        ("accent2", "accent2".into()),
        ("accent3", "accent3".into()),
        ("accent4", "accent4".into()),
        ("accent5", "accent5".into()),
        ("accent6", "accent6".into()),
        ("hlink", "hlink".into()),
        ("folHlink", "folHlink".into()),
    ])
}

/// The props a part takes when its source states none, by component, each at its path: an
/// import that finds the same value leaves it out (R1). A part's shape tree is
/// [`default_shape_tree`].
pub(crate) fn part_defaults(component: &str) -> Vec<(&'static [&'static str], Prop)> {
    match component {
        "Master" | "NotesMaster" | "HandoutMaster" => vec![(&["clrMap"], default_color_map())],
        "Presentation" => vec![(&["notesSz"], default_notes_size())],
        _ => Vec::new(),
    }
}

/// `p:notesSz` when the source gives none: the portrait page PowerPoint uses.
fn default_notes_size() -> Prop {
    object([
        ("cx", Prop::Number(6_858_000.0)),
        ("cy", Prop::Number(9_144_000.0)),
    ])
}

/// A deck built from its sources, and the layout it still needs: the frames of every
/// element a `Box` or item props place are computed from this plan, with the deck's fonts,
/// before the deck is complete.
#[derive(Debug, Clone)]
pub struct Built {
    pub deck: Deck,
    pub layout: LayoutPlan,
    /// The part each plan of `layout` lays out, as its position in the deck, one each in the
    /// same order.
    pub plan_parts: Vec<PartRef>,
    /// What the build found that does not keep the deck from being built: warnings and
    /// information.
    pub diagnostics: Vec<Diagnostic>,
    /// Where the deck's elements were written.
    pub sites: Sites,
    /// Where each slide's comments were written, by the slide's position.
    pub comments: Vec<CommentSites>,
    /// The slides each comment element yields comments on.
    pub comment_index: CommentIndex,
    /// How many slides hold ink and comments.
    pub tally: SlideTally,
}

/// Where a slide's comments were written: its modern comments, then its legacy ones, each in
/// the order the slide holds them (the order of [`Slide::comments`], then
/// [`Slide::legacy_comments`]). A comment written as an element of its own has that element's
/// site, its source and the calls it was built through; one written in a comment list, as an
/// imported deck writes them, has none. A slide taken from the build before shares its record.
pub type CommentSites = Arc<[Option<Site>]>;

/// The slides each comment element yields comments on, by the element's source: for each
/// source and slide key, how many of the slide's comments the element yields. A comment
/// written in a comment list has no source and no entry. A build taken from the build before
/// starts from that build's index and changes only the entries of the slides it built again
/// or moved, so one edit reads and writes the entries of the slides it touches; a clone
/// shares every entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommentIndex(OrdMap<(Source, String), u32>);

impl CommentIndex {
    /// The index of `slides`, each slide's key with where its comments were written.
    pub fn of<'a>(slides: impl IntoIterator<Item = (&'a str, &'a [Option<Site>])>) -> Self {
        let mut index = CommentIndex::default();
        for (key, sites) in slides {
            index.add(key, sites);
        }
        index
    }

    /// Counts the comments `sites` records on the slide keyed `key`.
    pub fn add(&mut self, key: &str, sites: &[Option<Site>]) {
        for source in sites.iter().flatten().filter_map(|s| s.source.as_ref()) {
            *self.0.entry((source.clone(), key.to_string())).or_insert(0) += 1;
        }
    }

    /// Takes back the comments `sites` records on the slide keyed `key`.
    pub fn remove(&mut self, key: &str, sites: &[Option<Site>]) {
        for source in sites.iter().flatten().filter_map(|s| s.source.as_ref()) {
            let entry = (source.clone(), key.to_string());
            match self.0.get(&entry).copied() {
                Some(n) if n > 1 => {
                    self.0.insert(entry, n - 1);
                }
                Some(_) => {
                    self.0.remove(&entry);
                }
                None => debug_assert!(false, "{source} was not counted on slide {key}"),
            }
        }
    }

    /// The slides the element written at `source` yields comments on: each slide's key with
    /// how many, in key order.
    pub fn slides<'a>(&'a self, source: &'a Source) -> impl Iterator<Item = (&'a str, u32)> + 'a {
        self.0
            .range((source.clone(), String::new())..)
            .take_while(move |((s, _), _)| s == source)
            .map(|((_, key), n)| (key.as_str(), *n))
    }

    /// Whether no comment element is counted.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// How many of a deck's slides hold ink and how many hold comments. A build taken from the
/// build before starts from that build's tally and changes it only for the slides it builds
/// again or drops, so asking whether the deck holds ink or comments costs nothing that grows
/// with the deck.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SlideTally {
    /// Slides holding ink ([`Slide::holds_ink`]).
    pub inked: u32,
    /// Slides holding a comment ([`Slide::holds_comments`]).
    pub commented: u32,
}

impl SlideTally {
    /// The tally of `slides`.
    pub fn of<'a>(slides: impl IntoIterator<Item = &'a Slide>) -> Self {
        let mut tally = SlideTally::default();
        for slide in slides {
            tally.add(slide);
        }
        tally
    }

    /// Counts `slide`.
    pub fn add(&mut self, slide: &Slide) {
        self.inked += u32::from(slide.holds_ink());
        self.commented += u32::from(slide.holds_comments());
    }

    /// Takes `slide` back out.
    pub fn remove(&mut self, slide: &Slide) {
        self.inked -= u32::from(slide.holds_ink());
        self.commented -= u32::from(slide.holds_comments());
    }
}

/// The props of a lifted component that go to the graphic frame showing it.
const FRAME_PROPS: &[&str] = &[
    "frame",
    "name",
    "placeholder",
    "graphicFrame",
    "morph",
    "descr",
    "decorative",
];

/// The URI of the graphic data that shows a chart.
const CHART_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
/// The URI of the graphic data that shows a diagram.
const DIAGRAM_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

struct Builder<'r> {
    /// The presentation's registry the deck is built with; the writer holds its shared core.
    registry: &'r Registry,
    writer: Writer<'r>,
    /// The chart parts lifted out of the shape trees so far.
    charts: Vec<Held<Chart>>,
    /// The extended chart parts lifted out of the shape trees so far.
    extended_charts: Vec<Held<ExtendedChart>>,
    /// The diagrams lifted out of the shape trees so far.
    diagrams: Vec<Held<Diagram>>,
    /// The comment authors the deck lists as written (an imported deck's authors part), whom a
    /// comment's author name resolves to first.
    imported_authors: Arc<ListedAuthors>,
    /// The comment authors met so far, in the order they first comment.
    authors: Vec<p188::Author>,
    /// The legacy comment authors met so far, and the index each one's next comment takes.
    legacy_authors: Vec<(p::CommentAuthor, i64)>,
    /// Every part's layout tree so far.
    plan: LayoutPlan,
    /// The part each plan of `plan` lays out, by its position in the deck, one each.
    plan_parts: Vec<PartRef>,
    /// Each layout's slide-root container props, its master's merged under its own.
    layout_roots: BTreeMap<String, BTreeMap<String, Prop>>,
    /// Where the elements written so far were written, by part.
    sites: Sites,
    /// Where the shape-tree elements of the part under way were written, taken when it is made
    /// ([`Builder::take_run`]).
    shape_sites: Vec<ShapeSite>,
    /// The deck's shared parts that stand before those this builder adds: none where it builds
    /// a deck from its first part, those of the slides before where it builds a slide of a
    /// deck again.
    base: Counts,
    /// The comment authors the slides built so far resolved, in order, with the IDs they
    /// resolved to: what each built slide keeps for the build after to ask for again.
    author_calls: Vec<AuthorCall>,
    /// The legacy comments built so far: the position of each among its slide's legacy
    /// comments, its author and the author's initials.
    legacy_calls: Vec<(usize, String, String)>,
    /// Whether a build read a position into what it wrote since this was last cleared.
    positions_read: bool,
    /// What builds read of the deck since this was last cleared.
    deck_reads: DeckReads,
    /// Whether the written-tree memo found the lint profiles and the numbers index as the
    /// build before left them, so a kept part's profiles and numbers answer as they did.
    settled: bool,
    /// The presentation's slide size in EMU, which a narration's picture is placed by.
    slide_size: (i64, i64),
    /// The language the presentation states for text that states none.
    language: Option<String>,
}

/// The size of the slides of the presentation `root` in EMU: the one it states, or the widescreen
/// size of a presentation that states none.
pub fn slide_size(root: &Node) -> (i64, i64) {
    let (cx, cy) = variants::slide_size(root).unwrap_or(variants::DEFAULT_SLIDE_SIZE);
    (cx.round() as i64, cy.round() as i64)
}

/// The slide-root container props a part's own props state, taken out of them.
fn take_root_props(props: &mut BTreeMap<String, Prop>) -> BTreeMap<String, Prop> {
    let names: Vec<String> = props
        .keys()
        .filter(|k| is_container_prop(k))
        .cloned()
        .collect();
    names
        .into_iter()
        .filter_map(|k| props.remove(&k).map(|v| (k, v)))
        .collect()
}

/// The structure components whose children the builder sorts into slots ([`Builder::slotted`]),
/// reporting a child no slot takes with the wrappers that would take it.
pub(crate) const SLOTTED: &[&str] = &[
    "Presentation",
    "Section",
    "Master",
    "Layout",
    "Slide",
    "Notes",
    "NotesMaster",
    "HandoutMaster",
];

/// What a slot takes, by the components it names: `Master`, or the slot's name.
fn slot_label(slot: &Slot) -> String {
    let names: Vec<&str> = slot
        .accept
        .iter()
        .filter_map(|a| match a {
            Accept::Component(c) => Some(*c),
            _ => None,
        })
        .collect();
    if names.is_empty() {
        slot.name.to_string()
    } else {
        names.join(" or ")
    }
}

impl<'r> Builder<'r> {
    /// A builder that has built nothing, for a presentation whose slides are `slide_size` and that
    /// states `language` for text that states none.
    fn new(
        registry: &'r Registry,
        writer: Writer<'r>,
        slide_size: (i64, i64),
        language: Option<String>,
    ) -> Self {
        Builder {
            registry,
            writer,
            charts: Vec::new(),
            extended_charts: Vec::new(),
            diagrams: Vec::new(),
            imported_authors: Arc::default(),
            authors: Vec::new(),
            legacy_authors: Vec::new(),
            plan: LayoutPlan::default(),
            plan_parts: Vec::new(),
            layout_roots: BTreeMap::new(),
            sites: Sites::default(),
            shape_sites: Vec::new(),
            base: Counts::default(),
            author_calls: Vec::new(),
            legacy_calls: Vec::new(),
            positions_read: false,
            deck_reads: DeckReads::default(),
            settled: false,
            slide_size,
            language,
        }
    }
}

impl Builder<'_> {
    fn finding(&mut self, code: Code, site: impl Into<Site>, message: String) {
        self.writer.finding(code, site, message);
    }

    /// `prop-unknown` for the prop `prop` of `node`, which the component `component` does
    /// not take; `key` names the node in the message.
    fn unknown_prop(&mut self, node: &Node, key: &str, component: &str, prop: &str) {
        self.writer.report(
            Diagnostic::new(
                Code::PropUnknown,
                format!("{key}: a {component} has no prop {prop}"),
            )
            .at(node)
            .prop(prop),
        );
    }

    /// The children of a structure component, each with the name of the slot it goes to
    /// (`docs/design/agent-authoring.md`, component metadata). A child no slot of
    /// `parent` takes, and one past its slot's limit, is reported and left out; space
    /// between elements is no child.
    fn slotted<'n>(&mut self, parent: &str, node: &'n Node) -> Vec<(&'static str, &'n Child)> {
        debug_assert!(SLOTTED.contains(&parent), "{parent} is not among SLOTTED");
        let registry = self.registry;
        let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
        let mut out = Vec::new();
        // A slot follows from the child's component alone: each is looked up once.
        let mut slots: Vec<(&str, Option<&'static Slot>)> = Vec::new();
        for child in &node.children {
            let source = match child {
                Child::Node(n) => n.source.as_ref().or(node.source.as_ref()),
                Child::Text(_) => node.source.as_ref(),
            };
            let slot = match child {
                Child::Node(n) => match slots.iter().find(|(c, _)| *c == n.component) {
                    Some((_, slot)) => *slot,
                    None => {
                        let slot = registry.slot_for(parent, child);
                        slots.push((&n.component, slot));
                        slot
                    }
                },
                Child::Text(_) => registry.slot_for(parent, child),
            };
            match (slot, child) {
                (Some(slot), _) => {
                    let count = counts.entry(slot.name).or_default();
                    *count += 1;
                    match slot.max {
                        Some(max) if *count > max => {
                            let what = match child {
                                Child::Node(n) => n.component.clone(),
                                Child::Text(_) => "text".into(),
                            };
                            let limit = if max == 1 {
                                "one".to_string()
                            } else {
                                format!("at most {max}")
                            };
                            let site = match child {
                                Child::Node(n) => Site::from(n),
                                Child::Text(_) => Site::from(source),
                            };
                            self.writer.report(
                                Diagnostic::new(
                                    Code::ChildCount,
                                    format!("a {parent} takes {limit} {what}"),
                                )
                                .at(site)
                                .at(source),
                            );
                        }
                        _ => out.push((slot.name, child)),
                    }
                }
                (None, Child::Text(t)) if t.trim().is_empty() => {}
                (None, Child::Text(t)) => self.writer.report(
                    Diagnostic::new(
                        Code::TextNotAllowed,
                        format!("a {parent} holds no text: {t:?}"),
                    )
                    .actual(t.as_str())
                    .at(source),
                ),
                (None, Child::Node(n)) => self.writer.child_not_allowed(
                    parent,
                    n,
                    node.source.as_ref(),
                    format!("a {parent} does not take {}", n.component),
                ),
            }
        }
        // A slot short of its least count: the writer cannot write the part without it.
        if let Some(ChildRule::Slots(slots)) = registry.children_of(parent) {
            for slot in slots.iter().filter(|s| s.min > 0) {
                let count = counts.get(slot.name).copied().unwrap_or(0);
                if count < slot.min {
                    let what = slot_label(slot);
                    self.writer.report(
                        Diagnostic::new(
                            Code::ChildCount,
                            format!(
                                "a {parent} takes at least {} {what}, given {count}",
                                slot.min
                            ),
                        )
                        .at(node.source.as_ref()),
                    );
                }
            }
        }
        out
    }

    /// Reports each end of the connectors at `routes` that names a connection site the preset of
    /// its shape does not have (`reference-dangling`): the connector states no frame, so there
    /// is nothing to draw it at. The sites of a geometry drawn from paths or inherited are
    /// known to the layout alone, which refuses such a connector itself. A point is no element
    /// of the file, so a bare number in one is reported here as a frame's is
    /// (`unit-missing`).
    fn report_ends(
        &mut self,
        group: &str,
        shapes: &[Child],
        routes: &BTreeMap<Vec<usize>, FreeEnds>,
    ) {
        if routes.is_empty() {
            return;
        }
        let mut presets: BTreeMap<&str, &str> = BTreeMap::new();
        let mut ends: Vec<(&Node, &'static str, &str, f64)> = Vec::new();
        let mut lengths: Vec<(&Node, &'static str, &Prop)> = Vec::new();
        each_element(group, shapes, &mut Vec::new(), &mut |location, node| {
            if routes.contains_key(location) {
                for prop in ["from", "to"] {
                    let Some(Prop::Object(end)) = node.props.get(prop) else {
                        continue;
                    };
                    if let (Some(Prop::String(shape)), Some(Prop::Number(site))) =
                        (end.get("shape"), end.get("site"))
                    {
                        ends.push((node, prop, shape.as_str(), *site));
                    }
                    let sides = ["x", "y"].into_iter();
                    lengths.extend(sides.filter_map(|side| Some((node, side, end.get(side)?))));
                }
            } else if let Some(key) = node.key.as_deref()
                && let Some(preset) = stated_preset(node)
            {
                presets.insert(key, preset);
            }
        });
        for (node, side, value) in lengths {
            let source = node.source.as_ref();
            self.writer
                .check_unit("p:CT_Connector", "units::Emu", side, value, source);
        }
        for (node, prop, shape, site) in ends {
            let Some(definition) = presets.get(shape).and_then(|name| preset(name)) else {
                continue;
            };
            let sites = definition
                .connection_sites(1.0, 1.0, &BTreeMap::new())
                .len();
            if site < sites as f64 {
                continue;
            }
            self.writer.report(
                Diagnostic::new(
                    Code::ReferenceDangling,
                    format!(
                        "{prop}: the shape {shape:?} is a {} and has no connection site {site}",
                        definition.name
                    ),
                )
                .prop(prop)
                .actual(site.to_string())
                .expected((0..sites).map(|i| i.to_string()))
                .at(node),
            );
        }
    }

    /// Takes the `Box`es out of a part's shapes, recording the part's layout tree under
    /// the slide-root container props it inherits.
    fn laid_out(
        &mut self,
        part: PartRef,
        id: &PartId,
        node: &Node,
        root_props: &BTreeMap<String, Prop>,
        shapes: Vec<Child>,
    ) -> Vec<Child> {
        let mut root_style = PlanStyle::default();
        for (name, value) in root_props {
            if let Err(e) = root_style.set(name, value.clone()) {
                self.writer.report(
                    Diagnostic::new(Code::ValueInvalid, e)
                        .prop(name.as_str())
                        .at(node),
                );
            }
        }
        let ct = match part {
            PartRef::Master(_) => "p:CT_SlideMaster",
            PartRef::Layout { .. } => "p:CT_SlideLayout",
            PartRef::Slide(_) => "p:CT_Slide",
            PartRef::NotesMaster => "p:CT_NotesMaster",
            PartRef::HandoutMaster => "p:CT_HandoutMaster",
        };
        let own = |n: &Node| self.part_own(ct, n);
        let root_source = node.source.clone();
        let fallback_style = root_style.clone();
        let element_kind = |component: &str| boxes::element_kind(self.registry, component);
        let group = self.registry.component_name("p:CT_GroupShape");
        let rules = BoxRules {
            element_kind: &element_kind,
            group: &group,
            take_area: &boxes::take_area,
            own: &own,
        };
        let mut expansion = box_walk::expand(
            &rules,
            self.writer.profiles.as_ref(),
            &self.writer.authored_numbers,
            node.source.as_ref(),
            root_style,
            shapes,
        );
        // A master's placeholder states its rectangle before a sketch or a fit reads its geometry.
        if matches!(part, PartRef::Master(_)) {
            self.with_master_geometry(&mut expansion.shapes);
        }
        for d in expansion.findings {
            self.writer.report(d.at(node));
        }
        let shapes: Vec<Child> = expansion
            .shapes
            .iter()
            .filter(|c| !matches!(c, Child::Node(n) if self.part_own(ct, n)))
            .cloned()
            .collect();
        let fits = fit_requests(&shapes);
        let group = self.registry.component_name("p:CT_GroupShape");
        let sketches = sketch_requests(&group, &shapes, expansion.root.as_ref(), &fits);
        let connector = self.registry.component_name("p:CT_Connector");
        let routes = route_requests(&group, &connector, &shapes);
        self.report_ends(&group, &shapes, &routes);
        // A sketched shape the layout fits to its text takes its path from the layout, after
        // the fit, and from nothing before it. A shape no evaluation placed has no element path
        // to be told apart by, and takes the registry's path as well.
        let entries: Vec<&Node> = shapes
            .iter()
            .filter_map(|c| match c {
                Child::Node(n) if n.component != "Preserved" => Some(&**n),
                _ => None,
            })
            .collect();
        for location in fits.intersection(&sketches) {
            if let [i] = location.as_slice()
                && let Some(n) = entries.get(*i)
                && !n.path.is_empty()
            {
                self.writer.sketched_after_fit.insert(n.path.clone());
            }
        }
        let root = expansion.root.or_else(|| {
            (!fits.is_empty() || !routes.is_empty() || !sketches.is_empty()).then(|| {
                LayoutNode::container(
                    PlanKey {
                        source: root_source,
                        key: None,
                        path: Vec::new(),
                    },
                    fallback_style,
                    Vec::new(),
                )
            })
        });
        if let Some(root) = root {
            let plan = Arc::new(PartPlan {
                part: id.clone(),
                root,
                boxes: expansion.boxes,
                groups: expansion.groups,
                areas: expansion
                    .areas
                    .into_iter()
                    .map(|(key, area)| (key, PlanArea::new(area)))
                    .collect(),
                fits,
                routes,
                sketches,
            });
            self.plan.parts.push(plan);
            self.plan_parts.push(part);
        }
        self.record_sites(id, &[], &shapes);
        expansion.shapes
    }

    /// Records where each element among `shapes`, the children of the shape tree or group at
    /// `location`, was written: preserved XML is no entry of its own, alternate content is
    /// one, and a group's members are counted inside it.
    fn record_sites(&mut self, part: &PartId, location: &[usize], shapes: &[Child]) {
        let group = self.registry.component_name("p:CT_GroupShape");
        let mut next = 0;
        for child in shapes {
            let Child::Node(n) = child else { continue };
            if n.component == "Preserved" {
                continue;
            }
            let mut here = location.to_vec();
            here.push(next);
            next += 1;
            if n.component == group {
                self.record_sites(part, &here, &n.children);
            }
            self.shape_sites.push(ShapeSite {
                part: part.clone(),
                location: here,
                site: Site::from(n),
                component: n.component.clone(),
            });
        }
    }

    /// Where the shape-tree elements of the part made last were written.
    fn take_run(&mut self) -> Arc<[ShapeSite]> {
        std::mem::take(&mut self.shape_sites).into()
    }

    /// Reports what a part read back is missing and what the model could not take.
    fn check<T: Element>(&mut self, node: &Node, key: &str, value: &T, xml: &str) {
        let mut missing = Vec::new();
        value.missing_required(&mut missing);
        let mut waived: BTreeMap<&str, usize> = BTreeMap::new();
        for entry in formula_refs(xml) {
            *waived.entry(entry).or_default() += 1;
        }
        for m in missing {
            if let Some(left) = waived.get_mut(m.as_str()).filter(|left| **left > 0) {
                *left -= 1;
                continue;
            }
            self.finding(
                Code::RequiredMissing,
                node,
                format!("{key}: required {m} is missing"),
            );
        }
        let mut problems = Vec::new();
        let wrote_preserved = self.writer.wrote_preserved.clone();
        // Alternate content the part wrote and the model keeps whole, because it chooses
        // none of its branches, is taken as written.
        let wrote_alternates = self.writer.wrote_alternates.clone();
        value.walk(&mut |owner, unknown| {
            problems.extend(unknown.rejected.iter().map(|r| rejected(owner, r)));
            // The markup compatibility attributes and the declarations they need are
            // written from the `markupCompatibility` prop; the model keeps them unread.
            let compatibility = |a: &&typecore_ooxml::Attr| {
                (*a.uri == *typecore_ooxml::MC
                    && typecore_ooxml::MC_PREFIX_LISTS.contains(&a.local.as_str()))
                    || *a.uri == *typecore_ooxml::XMLNS
            };
            problems.extend(unknown.attrs.iter().filter(|a| !compatibility(a)).map(|a| {
                Problem::new(
                    Code::PropUnknown,
                    format!("{owner} has no attribute {}", a.qname),
                )
                .prop(a.qname.as_str())
            }));
            for (_, fragment) in &unknown.children {
                let (uri, local) = fragment.root_name().unwrap_or_default();
                if uri == typecore_ooxml::MC
                    && local == "AlternateContent"
                    && wrote_alternates.contains(owner)
                {
                    continue;
                }
                if !wrote_preserved.contains(&(uri.to_string(), local.to_string())) {
                    problems.push(Problem::new(
                        Code::ChildNotAllowed,
                        format!("{owner} has no child {local}"),
                    ));
                }
            }
        });
        for p in problems {
            self.writer.report(p.context(key).at(node));
        }
    }

    /// Writes a part from a node and reads it back into its model type, reporting what
    /// the model could not take.
    fn part<T: Element + Default>(
        &mut self,
        ct: &str,
        qname: &str,
        node: &Node,
        key: &str,
    ) -> (T, Vec<Relationship>) {
        let mut rels = Vec::new();
        let value = self.piece(ct, qname, node, key, &mut rels);
        (value, rels)
    }

    /// Writes one element of a part built element by element and reads it back, as
    /// [`part`](Self::part) does a whole one. `rels` holds what the elements before it refer to,
    /// and takes what this one adds.
    fn piece<T: Element + Default>(
        &mut self,
        ct: &str,
        qname: &str,
        node: &Node,
        key: &str,
        rels: &mut Vec<Relationship>,
    ) -> T {
        self.writer.rels = std::mem::take(rels);
        let written = self.writer.piece(ct, qname, node, key);
        *rels = std::mem::take(&mut self.writer.rels);
        let Some(xml) = written else {
            self.finding(
                Code::PartInvalid,
                node,
                format!("the model has no type {ct}"),
            );
            return T::default();
        };
        let value: T = match typeslides_model::read_part(xml.as_bytes()) {
            Ok(v) => v,
            Err(e) => {
                self.finding(Code::PartInvalid, node, format!("{key}: {}", e.message));
                return T::default();
            }
        };
        self.check(node, key, &value, &xml);
        value
    }

    /// Lifts every chart among `children`, and among the children of their groups and of
    /// the branches of their alternate content, into a part of its own, and puts in its
    /// place the graphic frame that shows it.
    fn lift(&mut self, children: &[Child]) -> Vec<Child> {
        let group = self.registry.component_name("p:CT_GroupShape");
        let ole_object = self.registry.component_name("p:CT_OleObject");
        children
            .iter()
            .map(|c| match c {
                Child::Node(n) if n.component == "Chart" => Child::from(self.chart(n)),
                Child::Node(n) if n.component == "ExtendedChart" => {
                    Child::from(self.extended_chart(n))
                }
                Child::Node(n) if n.component == "SmartArt" => Child::from(self.smartart(n)),
                Child::Node(n) if n.component == "Diagram" => Child::from(self.diagram(n)),
                Child::Node(n) if n.component == ole_object => Child::from(self.ole_object(n)),
                // A group's members, and the branches of alternate content, hold shapes.
                Child::Node(n)
                    if n.component == group
                        || [ALTERNATE_CONTENT, CHOICE, FALLBACK]
                            .contains(&n.component.as_str()) =>
                {
                    let mut g = n.clone();
                    g.children = self.lift(&n.children).into();
                    Child::Node(g)
                }
                other => other.clone(),
            })
            .collect()
    }
}

/// The required `c:f` children `xml` leaves out where it may: a series reference of a
/// filtered series (`c15:filteredBarSeries` and the like) that names its data in
/// `c15:formulaRef` instead, as PowerPoint writes it (MS-ODRAWXML 2.6.1.15), one entry
/// (`c:CT_StrRef/f` or `c:CT_NumRef/f`) for each.
fn formula_refs(xml: &str) -> Vec<&'static str> {
    use quick_xml::events::Event;
    // Each open `c:strRef` or `c:numRef`: its entry, whether it holds `c:f`, and whether
    // it holds `c15:formulaRef`.
    let mut open: Vec<(&'static str, bool, bool)> = Vec::new();
    let mut depth_of: Vec<usize> = Vec::new();
    let mut depth = 0usize;
    let mut out = Vec::new();
    let mut reader = quick_xml::Reader::from_str(xml);
    loop {
        let (name, empty) = match reader.read_event() {
            Ok(Event::Start(e)) => (e.name().into_inner().as_bytes().to_vec(), false),
            Ok(Event::Empty(e)) => (e.name().into_inner().as_bytes().to_vec(), true),
            Ok(Event::End(_)) => {
                if depth_of.last() == Some(&depth) {
                    depth_of.pop();
                    if let Some((entry, f, formula_ref)) = open.pop()
                        && !f
                        && formula_ref
                    {
                        out.push(entry);
                    }
                }
                depth = depth.saturating_sub(1);
                continue;
            }
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => continue,
        };
        let child_of_ref = depth_of.last() == Some(&depth);
        match name.as_slice() {
            b"c:strRef" | b"c:numRef" if !empty => {
                let entry = if name == b"c:strRef" {
                    "c:CT_StrRef/f"
                } else {
                    "c:CT_NumRef/f"
                };
                open.push((entry, false, false));
                depth_of.push(depth + 1);
            }
            b"c:f" if child_of_ref => {
                if let Some(o) = open.last_mut() {
                    o.1 = true;
                }
            }
            b"c15:formulaRef" => {
                if let Some(o) = open.last_mut() {
                    o.2 = true;
                }
            }
            _ => {}
        }
        if !empty {
            depth += 1;
        }
    }
    out
}

/// What the model's reader said of an attribute value it did not read
/// (`@kern="12pt": …`): a number with a unit the field does not take is `unit-invalid`,
/// any other value `enum-invalid`.
fn rejected(owner: &str, rejected: &str) -> Problem {
    let message = format!("{owner} rejected {rejected}");
    let attribute = rejected
        .strip_prefix('@')
        .and_then(|r| r.split_once('='))
        .map(|(name, _)| name.to_string());
    let value = rejected
        .split_once("=\"")
        .and_then(|(_, rest)| rest.split_once("\":"))
        .map(|(value, _)| value.to_string());
    let has_unit = value.as_deref().is_some_and(|v| {
        let digits = v.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
        digits.len() < v.len() && !digits.is_empty() && digits.parse::<f64>().is_ok()
    });
    let code = if has_unit {
        Code::UnitInvalid
    } else {
        Code::EnumInvalid
    };
    let mut p = Problem::new(code, message);
    if let Some(a) = attribute {
        p = p.prop(a);
    }
    if let Some(v) = value {
        p = p.actual(v);
    }
    p
}

/// The locations, at the top of a shape tree whose children are `shapes`, of the shapes that
/// ask the build to fit their text (the `autofit` prop), counted as the tree is written:
/// preserved XML is no entry of its own.
fn fit_requests(shapes: &[Child]) -> BTreeSet<Vec<usize>> {
    shapes
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) if n.component != "Preserved" => Some(n),
            _ => None,
        })
        .enumerate()
        .filter(|(_, n)| n.props.contains_key("autofit"))
        .map(|(i, _)| vec![i])
        .collect()
}

/// Whether `node`, a shape or a picture, is a placeholder: it states the `placeholder`
/// convenience, or `ph` among its non-visual properties.
fn states_placeholder(node: &Node) -> bool {
    node.props.contains_key("placeholder")
        || ["nvSpPr", "nvPicPr"].iter().any(|nv| {
            matches!(
                node.props.get(*nv),
                Some(Prop::Object(o))
                    if matches!(o.get("nvPr"), Some(Prop::Object(pr)) if pr.contains_key("ph"))
            )
        })
}

/// Whether `node` asks for a sketch whose path only a layout can write: its line asks for a
/// sketch and it states no frame (it takes its frame from its slide layout or a `Box`), it
/// states no height and the build sets its height from its text (`autofit="shape"`), or it
/// states no geometry and takes one from its slide layout: a placeholder, or a library call,
/// which may write one.
fn sketch_awaits_layout(node: &Node) -> bool {
    if !convenience::sketch_requested(&node.props) {
        return false;
    }
    let sp_pr = match node.props.get("spPr") {
        Some(Prop::Object(sp)) => Some(sp),
        _ => None,
    };
    let states_geometry = node.props.contains_key("geometry")
        || sp_pr.is_some_and(|sp| sp.contains_key("prstGeom") || sp.contains_key("custGeom"));
    let placeholder = states_placeholder(node);
    let library_call = !matches!(node.component.as_str(), "Shape" | "Picture");
    if !states_geometry && (placeholder || library_call) {
        return true;
    }
    let frame = node.props.get("frame");
    let framed = frame.is_some()
        || sp_pr.is_some_and(
            |sp| matches!(sp.get("xfrm"), Some(Prop::Object(x)) if x.contains_key("ext")),
        );
    let fits_text = matches!(node.props.get("autofit"), Some(Prop::String(a)) if a == "shape")
        && !matches!(frame, Some(Prop::Object(f)) if f.contains_key("height"));
    !framed || fits_text
}

/// The preset `node` states as its geometry, by its name.
fn stated_preset(node: &Node) -> Option<&str> {
    match node.props.get("geometry")? {
        Prop::String(name) => Some(name),
        Prop::Object(o) => match o.get("preset")? {
            Prop::String(name) => Some(name),
            _ => None,
        },
        _ => None,
    }
}

/// Hands `each` every element among `shapes` (the entries of a shape tree or of the group at
/// `location`, `group` naming the group component) that is no group, with its location, counted
/// as [`Builder::record_sites`] counts it.
fn each_element<'n>(
    group: &str,
    shapes: &'n [Child],
    location: &mut Vec<usize>,
    each: &mut impl FnMut(&[usize], &'n Node),
) {
    let mut next = 0;
    for child in shapes {
        let Child::Node(n) = child else { continue };
        if n.component == "Preserved" {
            continue;
        }
        location.push(next);
        next += 1;
        if n.component == group {
            each_element(group, &n.children, location, each);
        } else {
            each(location, n);
        }
        location.pop();
    }
}

/// Whether `node`, a connector, says where both of its ends stand (at a shape or at a point)
/// and states no frame: the build routes it from one to the other, so an edit that moves a
/// shape it names writes the shape alone.
fn awaits_route(node: &Node) -> bool {
    let nested = |path: [&str; 2]| match node.props.get(path[0]) {
        Some(Prop::Object(o)) => o.get(path[1]),
        _ => None,
    };
    let ends = nested(["nvCxnSpPr", "cNvCxnSpPr"]);
    let named = |prop: &str, element: &str| {
        node.props.contains_key(prop)
            || matches!(ends, Some(Prop::Object(o)) if o.contains_key(element))
    };
    named("from", "stCxn")
        && named("to", "endCxn")
        && !node.props.contains_key("frame")
        && nested(["spPr", "xfrm"]).is_none()
}

/// The connectors among `shapes` (a part's shape-tree entries, `connector` naming the
/// component) that the build routes ([`awaits_route`]), each with the ends it gives as points.
fn route_requests(
    group: &str,
    connector: &str,
    shapes: &[Child],
) -> BTreeMap<Vec<usize>, FreeEnds> {
    let mut out = BTreeMap::new();
    each_element(group, shapes, &mut Vec::new(), &mut |location, node| {
        if node.component == connector && awaits_route(node) {
            let ends = ["from", "to"].map(|end| convenience::free_end(node.props.get(end)?));
            out.insert(location.to_vec(), ends);
        }
    });
    out
}

/// The shapes among `shapes` (a part's shape-tree entries, `group` naming the group
/// component) whose line asks for a sketch and whose size the build sets or that state none:
/// the leaves of `root`, the shapes of `fits`, and those whose path only a layout can write
/// ([`sketch_awaits_layout`]).
fn sketch_requests(
    group: &str,
    shapes: &[Child],
    root: Option<&PlanNode>,
    fits: &BTreeSet<Vec<usize>>,
) -> BTreeSet<Vec<usize>> {
    fn leaves(node: &PlanNode, out: &mut BTreeSet<Vec<usize>>) {
        match &node.kind {
            NodeKind::Leaf(el) => {
                out.insert(el.location.clone());
            }
            NodeKind::Container(children) => children.iter().for_each(|c| leaves(c, out)),
        }
    }
    let mut laid = BTreeSet::new();
    if let Some(root) = root {
        leaves(root, &mut laid);
    }
    let mut out = BTreeSet::new();
    each_element(group, shapes, &mut Vec::new(), &mut |location, node| {
        if convenience::sketch_requested(&node.props)
            && (sketch_awaits_layout(node) || laid.contains(location) || fits.contains(location))
        {
            out.insert(location.to_vec());
        }
    });
    out
}

#[cfg(test)]
mod formula_ref_tests {
    use super::formula_refs;

    #[test]
    fn a_reference_naming_its_data_in_formula_ref_may_leave_out_its_formula() {
        let filtered = concat!(
            r#"<c:ser><c:tx><c:strRef><c:extLst><c:ext uri="{02D57815-91ED-43cb-92C2-25804820EDAC}">"#,
            r#"<c15:formulaRef><c15:sqref>'S'!$B$1</c15:sqref></c15:formulaRef></c:ext></c:extLst>"#,
            r#"</c:strRef></c:tx><c:val><c:numRef><c:extLst><c:ext uri="x"><c15:formulaRef>"#,
            r#"<c15:sqref>'S'!$B$2</c15:sqref></c15:formulaRef></c:ext></c:extLst></c:numRef>"#,
            r#"</c:val></c:ser>"#,
        );
        assert_eq!(formula_refs(filtered), ["c:CT_StrRef/f", "c:CT_NumRef/f"]);
        // A reference with neither, or with its formula, waives nothing.
        assert!(formula_refs("<c:strRef><c:strCache/></c:strRef>").is_empty());
        assert!(
            formula_refs(concat!(
                "<c:numRef><c:f>'S'!$A$1</c:f><c:extLst><c:ext uri=\"x\"><c15:formulaRef/>",
                "</c:ext></c:extLst></c:numRef>"
            ))
            .is_empty()
        );
    }
}
