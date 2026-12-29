//! The library components' expansions: each one a pure function of a call's props and
//! children, and of the palette of the master its slide stands on where it asks for that,
//! that returns a tree of registered components (`docs/design/agent-authoring.md`,
//! component tiers and entry points).
//!
//! The JSX runtime hands a library component over as an element like any other, and the
//! deck builder expands it before it reads the tree, so a library prop's error is reported
//! at the call the author wrote. The `shape` prop is residue: schema props of the
//! expansion's root, deep-merged over what the expansion writes, `null` deleting the value
//! it lands on. A layout prop goes to the root as it is, a component whose props are over a
//! type's takes that type's and writes them itself, and any other prop the component does not
//! declare is refused; an expansion that reads a prop its record does not declare fails, so a
//! record states every prop its expansion takes. [`Registry::raise`] goes the other way.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use crate::Registry;
use crate::contract::{ComponentContract, DESIGN_PROP, DesignMeta};
use crate::convenience::CONVENIENCE;
use crate::deck::SLOTTED;
use crate::deck::resite::Moves;
use crate::deck_components::{DeckComponents, Spliced};
use crate::lint::WrittenMemo;
use crate::meta::{ChildRule, LayoutProps, PropSource, Record};
use crate::structure::{
    Answer, DeckStructure, Facts, StructureMemo, StructureRead, StructureReads,
};
use typecore_registry::diagnostic::nearest;
use typecore_registry::layout::{CONTAINER_PROPS, ITEM_PROPS};
use typecore_registry::node::{
    Child, ElementPath, FastBuild, Node, PathMap, PathSet, PathStep, Prop, Shared,
};
use typecore_registry::queries::Accepted;
use typecore_registry::steps::yield_now;
use typecore_registry::write::prop_names;
use typecore_registry::{Code, Diagnostic, Replaced, Severity};

mod anew;
pub(crate) use anew::Reexpanded;
mod animate;
pub mod cells;
mod chart;
mod chart_check;
pub(crate) mod conformance;
mod content;
mod designs;
pub(crate) mod diagram;
pub mod diagram_read;
pub(crate) mod drawn;
pub mod files;
// The generated tables import every type a table may name.
#[rustfmt::skip]
#[allow(unused_imports)]
pub(crate) mod generated;
mod js;
mod merge;
mod palette;
pub mod pins;
mod raise;
pub(crate) use raise::Candidates;
#[cfg(test)]
pub(crate) use raise::NODES_NORMALISED;
mod raise_chart;
mod raise_table;
pub(crate) mod sample;
mod structure;
pub(crate) mod subject;
mod table;
mod text;
pub(crate) mod versions;

#[cfg(test)]
mod tests;

pub(crate) use animate::saved as saved_timing;
pub(crate) use animate::sequence::{hold, triggered_sequence};
pub use animate::{EffectPreset, effect_presets};
pub(crate) use animate::{
    GROUP_KINDS, Listed, ParagraphText, ShapeText, TOGETHER, Trigger, WAITING, bookmarks_of,
    divided, effects_of, number_nodes, started, states_kinds, target,
};
use merge::layer;
pub(crate) use merge::{deep_merge, strip_nulls};
use palette::{Palette, Palettes};
use pins::Pins;
pub(crate) use raise::json_prop;
pub use structure::{Numbered, WrittenName, WrittenNumber, written_names, written_numbers};

/// A library component call: its props, children, key and source.
pub(crate) struct Call<'n> {
    pub name: &'n str,
    /// The call's key, which a diagram's shapes take theirs from.
    pub key: Option<&'n str>,
    pub props: BTreeMap<String, Prop>,
    pub children: &'n [Child],
    /// The props the component's record declares, `None` for a component with none.
    declared: Option<Vec<&'static str>>,
    /// The props read that `declared` does not hold.
    undeclared: &'n RefCell<Vec<String>>,
    /// The palette of the master the call's slide stands on, `None` where none is known.
    palette: Option<&'n Palette>,
    /// Set when the expansion asks for the palette.
    consulted: Option<&'n Cell<bool>>,
    /// The deck structure, `None` outside a deck.
    structure: Option<&'n DeckStructure>,
    /// The key of the slide the call stands on.
    here: Option<&'n str>,
    /// Where the expansion's reads of the structure are noted.
    reads: Option<&'n RefCell<StructureReads>>,
}

/// A deck's tree with every library component call expanded, and what was found on the way.
pub(crate) struct ExpandedTree {
    pub(crate) root: Node,
    /// What the child checks and the expansions found: an error keeps the deck from being
    /// built.
    pub(crate) findings: Vec<Diagnostic>,
    /// What the checks of the deck structure found ([`Checks::findings`]): the deck is built
    /// with every one of them, the errors included.
    ///
    /// [`Checks::findings`]: crate::structure::Checks::findings
    pub(crate) structure: Vec<Diagnostic>,
}

impl ExpandedTree {
    /// The tree and everything found, the structure's checks after the rest.
    pub(crate) fn joined(mut self) -> (Node, Vec<Diagnostic>) {
        self.findings.append(&mut self.structure);
        (self.root, self.findings)
    }
}

/// The structure of a call expanded outside a deck: no sections, slides or footnotes.
static NO_STRUCTURE: DeckStructure = DeckStructure::EMPTY;

impl<'n> Call<'n> {
    /// A prop the caller gave, `null` read as absent.
    pub fn get(&self, name: &str) -> Option<&Prop> {
        self.read(name);
        self.props.get(name).filter(|p| **p != Prop::Null)
    }

    /// Takes a prop out of the call, `null` read as absent.
    pub fn take(&mut self, name: &str) -> Option<Prop> {
        self.read(name);
        self.props.remove(name).filter(|p| *p != Prop::Null)
    }

    /// The palette of the master the call's slide stands on, `None` where none is known.
    /// An expansion that asks is expanded again when the palette changes, so it asks only
    /// where its result depends on it.
    pub fn palette(&self) -> Option<Palette> {
        if let Some(consulted) = self.consulted {
            consulted.set(true);
        }
        self.palette.copied()
    }

    /// What `read` answers in the deck structure, noted so the expansion is made again when
    /// the answer changes.
    pub fn structure(&self, read: StructureRead) -> Answer {
        read_structure(self.structure, self.reads, read)
    }

    /// The key of the slide the call stands on, `None` outside a slide. An expansion that asks
    /// is taken again only on the slide of that key.
    pub fn here(&self) -> Option<&'n str> {
        let here = self.here?;
        if let Some(reads) = self.reads {
            reads.borrow_mut().stood_on(here);
        }
        Some(here)
    }

    /// Notes a read of `name` the record does not declare.
    fn read(&self, name: &str) {
        if let Some(declared) = &self.declared
            && !declared.contains(&name)
        {
            self.undeclared.borrow_mut().push(name.to_string());
        }
    }

    /// The call handed on to the expansion of `component`, whose record's props it is read
    /// against from here: a library component that writes another one's tree (`Title` a
    /// `Placeholder`) gives it the props it states and the defaults it adds.
    pub fn handed_to(self, component: &str, children: &'n [Child]) -> Call<'n> {
        Call {
            name: self.name,
            key: self.key,
            props: self.props,
            children,
            declared: record(component).map(declared),
            undeclared: self.undeclared,
            palette: self.palette,
            consulted: self.consulted,
            structure: self.structure,
            here: self.here,
            reads: self.reads,
        }
    }
}

/// The library versions an expansion read, by pin key: what a kept expansion is checked
/// against before it is taken again.
pub(crate) type Versions = BTreeMap<String, u32>;

/// What `read` answers in `structure` (none outside a deck), noted in `reads`.
fn read_structure(
    structure: Option<&DeckStructure>,
    reads: Option<&RefCell<StructureReads>>,
    read: StructureRead,
) -> Answer {
    let structure = structure.unwrap_or(&NO_STRUCTURE);
    match reads {
        Some(reads) => reads.borrow_mut().read(structure, read),
        None => structure.answer(&read),
    }
}

/// What a library call is expanded in: the palettes of the deck's masters, the palette of
/// the slide the call stands on, and whether an expansion asked for it; the deck structure,
/// the key of the slide the call stands on, where the structure's reads are noted, the
/// library versions the deck pins and the ones the expansion read.
#[derive(Clone, Copy)]
pub(crate) struct Scope<'a> {
    palettes: Option<&'a Palettes>,
    palette: Option<Palette>,
    consulted: Option<&'a Cell<bool>>,
    pins: &'a Pins,
    read: Option<&'a RefCell<Versions>>,
    structure: Option<&'a DeckStructure>,
    here: Option<&'a str>,
    reads: Option<&'a RefCell<StructureReads>>,
    /// The deck's own components and designs, which answer the calls they name.
    deck: Option<&'a DeckComponents>,
    /// Set to the deck components an expansion asked for.
    asked: Option<&'a RefCell<BTreeSet<String>>>,
}

impl<'a> Scope<'a> {
    /// A call standing on no master known, in no deck, built at the versions `pins` pin.
    fn none(pins: &'a Pins) -> Self {
        Scope {
            palettes: None,
            palette: None,
            consulted: None,
            pins,
            read: None,
            structure: None,
            here: None,
            reads: None,
            deck: None,
            asked: None,
        }
    }

    /// The scope of a deck's root, whose own components are `deck`.
    fn of(
        palettes: &'a Palettes,
        structure: &'a DeckStructure,
        deck: Option<&'a DeckComponents>,
        pins: &'a Pins,
    ) -> Self {
        Scope {
            palettes: Some(palettes),
            structure: Some(structure),
            deck,
            ..Scope::none(pins)
        }
    }

    /// This scope noting in `asked` the deck components an expansion reads.
    fn asking(self, asked: &'a RefCell<BTreeSet<String>>) -> Self {
        Scope {
            asked: Some(asked),
            ..self
        }
    }

    /// The deck component and design `node` calls, noted as asked for.
    fn deck_call(self, registry: &Registry, node: &Node) -> Option<(&'a DeckComponents, String)> {
        let deck = self.deck?;
        let (tag, design) = deck.call_of(registry, node)?;
        if let Some(asked) = self.asked {
            asked.borrow_mut().insert(tag.to_string());
        }
        Some((deck, design))
    }

    /// This scope noting in `consulted` the expansions that ask for the palette, in `reads`
    /// what they read of the deck structure and in `read` the library versions they take.
    fn noting(
        self,
        consulted: &'a Cell<bool>,
        reads: &'a RefCell<StructureReads>,
        read: &'a RefCell<Versions>,
    ) -> Self {
        Scope {
            consulted: Some(consulted),
            reads: Some(reads),
            read: Some(read),
            ..self
        }
    }

    /// The scope inside `node`: a master gives its own palette, a slide that of the layout it
    /// names.
    fn entering(self, node: &Node) -> Self {
        match node.component.as_str() {
            "Master" => Scope {
                palette: palette::of_master(node),
                ..self
            },
            "Slide" => Scope {
                palette: self.palettes.and_then(|p| p.of_slide(node)),
                here: self.structure.and_then(|s| s.key_at(&node.path)),
                ..self
            },
            _ => self,
        }
    }

    /// Notes the versions the pins give the contract and design a call of `component` names
    /// (`design` the name it states, if any): the expansion depends on them.
    fn read_versions(&self, contract: &str, design: &str) {
        if let Some(read) = self.read {
            let mut read = read.borrow_mut();
            read.insert(pins::contract_key(contract), self.pins.contract(contract));
            read.insert(
                pins::design_key(contract, design),
                self.pins.design(contract, design),
            );
        }
    }
}

/// What an expansion returns: the tree, or why the call cannot expand.
pub(crate) type Expanded = Result<Node, String>;

/// One library component's expansion.
type Expand = fn(Call<'_>) -> Expanded;

/// Every library component with an expansion of its own, by name: the placeholder and
/// animation components, which are no contract. A contract's tag expands through its
/// design ([`NATIVES`]).
const EXPANSIONS: &[(&str, Expand)] = &[
    ("Placeholder", text::placeholder),
    ("Title", text::title),
    ("CenteredTitle", text::centered_title),
    ("Subtitle", text::subtitle),
    ("TextBox", text::text_box),
    ("SlideNumber", text::slide_number),
    ("DateTime", text::date_time),
    ("Footer", text::footer),
    ("Animate", animate::animate),
    ("Agenda", structure::agenda),
    ("Footnote", structure::footnote),
    ("Footnotes", structure::footnotes),
    ("SourceList", structure::source_list),
    ("SlideRef", structure::slide_ref),
];

/// The native designs, by the name their design records give: each a registry expansion
/// that draws one design of a library contract (`docs/design/component-model.md`, the
/// library package). A published version's expansion never changes.
const NATIVES: &[(&str, Expand)] = &[
    ("bullet_list", text::bullet_list),
    ("data_table", table::data_table),
    ("bar_chart", chart::bar_chart),
    ("line_chart", chart::line_chart),
    ("pie_chart", chart::pie_chart),
    ("area_chart", chart::area_chart),
    ("scatter_chart", chart::scatter_chart),
    ("radar_chart", chart::radar_chart),
    ("kpi_tile", content::kpi_tile),
    ("kpi_headline", content::kpi_headline),
    ("takeaway_band", content::takeaway_band),
    ("quote_block", content::quote_block),
    ("numbered_badge", content::numbered_badge),
    ("callout", content::callout),
    ("swatch", content::swatch),
    ("source_note", content::source_note),
    ("chevron_steps", diagram::chevron_steps),
    ("cycle", diagram::cycle),
    ("hierarchy", diagram::hierarchy),
    ("lanes", diagram::lanes),
    ("venn", diagram::venn),
    ("quadrant", diagram::quadrant),
    ("tapered_stack", diagram::tapered_stack),
    ("hub_spoke", diagram::hub_spoke),
];

/// The record of a library component.
fn record(name: &str) -> Option<&'static Record> {
    crate::meta::library_records()
        .iter()
        .find(|r| r.name == name)
}

/// The props a library component declares.
fn declared(record: &Record) -> Vec<&'static str> {
    match record.props {
        PropSource::Declared(props)
        | PropSource::DeclaredOver {
            declared: props, ..
        } => props.iter().map(|p| p.name).collect(),
        PropSource::Schema(_) => Vec::new(),
    }
}

/// The layout props a library component takes and hands to its expansion's root.
fn layout_props(record: &Record) -> Vec<&'static str> {
    let (item, container) = match record.layout {
        LayoutProps::None => (false, false),
        LayoutProps::Item => (true, false),
        LayoutProps::Container => (false, true),
        LayoutProps::ContainerItem => (true, true),
    };
    let mut out = Vec::new();
    if item {
        out.extend_from_slice(ITEM_PROPS);
    }
    if container {
        out.extend_from_slice(CONTAINER_PROPS);
    }
    out
}

impl Registry {
    /// The props a call of `record`'s component takes of the type its own props are over: the
    /// type's schema props and their convenience forms, without the ones the record leaves out;
    /// none for a component whose props are declared alone.
    fn over_props(&self, record: &Record) -> Vec<String> {
        let PropSource::DeclaredOver { over, omit, .. } = record.props else {
            return Vec::new();
        };
        let schema = self.type_of(over).map(|ty| prop_names(&ty));
        CONVENIENCE
            .iter()
            .filter(|(ct, ..)| *ct == over)
            .map(|(_, name, ..)| (*name).to_string())
            .chain(
                schema
                    .iter()
                    .flat_map(|names| names.iter().map(|(name, _)| name.clone())),
            )
            .filter(|name| !omit.contains(&name.as_str()))
            .collect()
    }

    /// Every prop a call of `contract`'s own tag takes where the design `drawing` draws it:
    /// the roles written as props, the settings, `design`, the design's settings and the
    /// layout props the component hands its expansion's root. A swap to another component
    /// keeps only these (`docs/design/component-model.md`, 「바꾸기」).
    pub fn call_props(
        &self,
        contract: &ComponentContract,
        drawing: &DesignMeta,
    ) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = contract
            .roles
            .iter()
            .filter(|r| !r.children)
            .map(|r| r.name)
            .collect();
        out.extend(contract.settings.iter().map(|s| s.name));
        out.push(DESIGN_PROP);
        out.extend(drawing.settings.iter().map(|s| s.name));
        if let Some(record) = record(contract.id) {
            out.extend(layout_props(record));
        }
        out
    }

    /// The names of the native designs the registry can expand.
    pub fn native_designs(&self) -> Vec<&'static str> {
        NATIVES.iter().map(|(n, _)| *n).collect()
    }

    /// Whether `name` is a library component the builder expands: one with an expansion of
    /// its own, a library contract's tag, or an alias tag.
    pub fn is_library(&self, name: &str) -> bool {
        EXPANSIONS.iter().any(|(n, _)| *n == name) || self.contract_of_tag(name).is_some()
    }

    /// [`chosen`](Self::chosen) at the versions `scope` pins, noting them in the scope.
    fn pinned_chosen(
        &self,
        call: &Node,
        scope: Scope<'_>,
    ) -> Option<Result<designs::Chosen, Box<Diagnostic>>> {
        let (component, design) = match self.alias(&call.component) {
            Some(alias) => (alias.component, Some(alias.design.to_string())),
            None => (
                self.contract(&call.component)?.id,
                match call.props.get(DESIGN_PROP) {
                    Some(Prop::String(s)) => Some(s.clone()),
                    _ => None,
                },
            ),
        };
        let design = design.or_else(|| self.contract(component).map(|c| c.default_design.into()));
        if let Some(design) = design {
            scope.read_versions(component, &design);
        }
        self.chosen(call, scope.pins)
    }

    /// The tree a library component call expands to, registered components only: the
    /// call's `shape` deep-merged over its root, which takes the call's layout props, key
    /// and source. A call of a component that is not a library component comes back as it
    /// is; an effect expands only inside `Animate`, which reads it. A contract's tag expands
    /// through the design its `design` prop names (`docs/design/component-model.md`). A call
    /// with no deck behind it is expanded at the newest versions of the library; a deck's
    /// build expands at the versions the deck pins ([`expand_tree_pinned`](Self::expand_tree_pinned)).
    pub fn expand(&self, call: &Node) -> Result<Node, Box<Diagnostic>> {
        self.expand_in(call, Scope::none(self.newest_pins()))
    }

    /// [`expand`](Self::expand) for a call standing on the slide `here` of a deck whose
    /// structure is `structure`, with the values of the structure its expansion read
    /// (`docs/design/deck-inputs.md`, 「전개와 메모」).
    pub fn expand_with(
        &self,
        call: &Node,
        structure: &DeckStructure,
        here: Option<&str>,
    ) -> Result<(Node, StructureReads), Box<Diagnostic>> {
        let reads = RefCell::new(StructureReads::default());
        let scope = Scope {
            structure: Some(structure),
            here,
            reads: Some(&reads),
            ..Scope::none(self.newest_pins())
        };
        let node = self.expand_in(call, scope)?;
        Ok((node, reads.into_inner()))
    }

    /// [`expand`](Self::expand) for a call standing in `scope`. A call of a tree design
    /// expands to the one root the JSX runtime drew for it; [`expand_tree`](Self::expand_tree)
    /// puts every root a tree design drew in the call's place.
    fn expand_in(&self, call: &Node, scope: Scope<'_>) -> Result<Node, Box<Diagnostic>> {
        if let Some(drawn) = self.drawn(call, scope) {
            let mut roots = drawn?;
            if roots.len() != 1 {
                return Err(Box::new(
                    Diagnostic::new(
                        Code::LibraryInvalid,
                        format!(
                            "<{}> draws {} elements, not one block",
                            call.component,
                            roots.len()
                        ),
                    )
                    .at(call),
                ));
            }
            let mut findings = Vec::new();
            let out = self.expand_node(roots.remove(0), &mut findings, scope);
            return match findings.into_iter().find(|f| f.severity == Severity::Error) {
                Some(f) => Err(Box::new(f)),
                None => out.ok_or_else(|| {
                    Box::new(
                        Diagnostic::new(
                            Code::LibraryInvalid,
                            format!("<{}> expands to nothing", call.component),
                        )
                        .at(call),
                    )
                }),
            };
        }
        let (expansion, names, given, chosen) =
            match EXPANSIONS.iter().find(|(n, _)| *n == call.component) {
                Some((_, expansion)) => (
                    *expansion,
                    record(&call.component).map(declared),
                    call.props.clone(),
                    None,
                ),
                None => match self.pinned_chosen(call, scope) {
                    None => return Ok(call.clone()),
                    Some(chosen) => {
                        let chosen = chosen?;
                        let takes = chosen.takes(self.alias(&call.component).is_some());
                        let given = chosen.handed(call.props.clone());
                        let Some(expansion) = chosen.expansion else {
                            return Err(Box::new(
                                Diagnostic::new(
                                    Code::LibraryInvalid,
                                    format!("<{}> has no native expansion", call.component),
                                )
                                .at(call),
                            ));
                        };
                        (expansion, Some(takes), given, Some(chosen))
                    }
                },
            };
        let finding = |message: String| {
            Box::new(
                Diagnostic::new(
                    Code::LibraryInvalid,
                    format!("<{}> {message}", call.component),
                )
                .at(call),
            )
        };
        let mut props = given;
        let mut layout = BTreeMap::new();
        let mut shape = None;
        if let Some(record) = record(&call.component) {
            let names = names.clone().unwrap_or_default();
            let layout_names = layout_props(record);
            let over = self.over_props(record);
            for (k, v) in &call.props {
                if names.contains(&k.as_str()) || over.contains(k) {
                    continue;
                }
                if !layout_names.contains(&k.as_str()) {
                    let hint = match chosen.as_ref().and_then(|c| self.design_taking(c, k)) {
                        Some(other) => format!(
                            "; {k} is a design setting of design {other}, not of {}",
                            chosen.as_ref().map_or("", |c| c.design.id)
                        ),
                        None if names.contains(&"shape") => {
                            "; give the schema props of what it expands to in `shape`".into()
                        }
                        None => String::new(),
                    };
                    let offered = names
                        .iter()
                        .chain(&layout_names)
                        .copied()
                        .chain(over.iter().map(String::as_str));
                    return Err(Box::new(
                        Diagnostic::new(
                            Code::PropUnknown,
                            format!("<{}> has no prop {k}{hint}", call.component),
                        )
                        .prop(k.as_str())
                        .expected(nearest(k, offered, 5))
                        .at(call),
                    ));
                }
                layout.insert(k.clone(), v.clone());
            }
            for k in layout.keys() {
                props.remove(k);
            }
            if names.contains(&"shape") {
                shape = props.remove("shape").filter(|p| *p != Prop::Null);
            }
        }
        // What the expansion may read: the props the call takes, without `design` and the
        // roles its design does not draw, which it is not handed.
        let hidden = chosen
            .as_ref()
            .map(designs::Chosen::hidden)
            .unwrap_or_default();
        // An expansion is shared by the versions of its design, so it may read a prop only a
        // newer version declares; a call states one only when its own version declares it
        // (`prop-unknown` above).
        let newer = chosen
            .as_ref()
            .map(|c| self.props_of_newer_versions(c))
            .unwrap_or_default();
        let readable = names.map(|names| {
            names
                .into_iter()
                .chain(newer.iter().copied())
                .filter(|n| *n != DESIGN_PROP && !hidden.contains(n))
                .collect::<Vec<_>>()
        });
        // A footnote stands in a slide's text: in a deck, one the structure does not hold is
        // written where no slide holds it.
        if call.component == "Footnote"
            && scope.structure.is_some_and(|s| s.deck)
            && let Some(id) = structure::footnote_id(call)
            && read_structure(scope.structure, scope.reads, StructureRead::Footnote(id))
                == Answer::Footnote(None)
        {
            return Err(Box::new(
                Diagnostic::new(
                    Code::ChildNotAllowed,
                    "a Footnote stands in the text of a slide, not here",
                )
                .at(call),
            ));
        }
        let undeclared = RefCell::new(Vec::new());
        let expanded = expansion(Call {
            name: &call.component,
            key: call.key.as_deref(),
            props,
            children: &call.children,
            declared: readable,
            undeclared: &undeclared,
            palette: scope.palette.as_ref(),
            consulted: scope.consulted,
            structure: scope.structure,
            here: scope.here,
            reads: scope.reads,
        });
        let read = undeclared.into_inner();
        if !read.is_empty() {
            return Err(finding(format!(
                "reads {read:?}, which its record does not declare"
            )));
        }
        let mut out = expanded.map_err(finding)?;
        out.props.extend(layout);
        match shape {
            // An expansion that writes another library component hands the residue on to
            // that component's own `shape`, its `null`s kept for the root they delete from.
            Some(Prop::Object(over)) if self.is_library(&out.component) => {
                let inner = match out.props.remove("shape") {
                    Some(Prop::Object(inner)) => inner,
                    _ => BTreeMap::new(),
                };
                out.props
                    .insert("shape".into(), Prop::Object(layer(inner, over)));
            }
            Some(Prop::Object(over)) => out.props = deep_merge(out.props, over),
            Some(_) => {
                return Err(finding(
                    "shape is an object of the shape's schema props".into(),
                ));
            }
            None => {}
        }
        chart_check::check(&call.component, &call.props, &out).map_err(finding)?;
        if out.key.is_none() {
            out.key = call.key.clone();
        }
        stand_at(&mut out, call);
        // An expansion may write another library component (`BulletList` a `TextBox`).
        let mut findings = Vec::new();
        let out = self.expand_node(out, &mut findings, scope);
        match findings.into_iter().find(|f| f.severity == Severity::Error) {
            Some(f) => Err(Box::new(f)),
            None => out.ok_or_else(|| finding("expands to nothing".into())),
        }
    }

    /// `root` with every library component call expanded and every `null` the residue
    /// left taken out; each call that cannot expand is a finding and is left out.
    ///
    /// The structure components expand with the deck structure made from `root`; a
    /// `SlideRef` to no slide is `reference-dangling` and a slide whose footnotes no
    /// `Footnotes` or `SourceList` shows is a `footnote-unplaced` warning, both reported
    /// after the expansions' findings.
    pub fn expand_tree(&self, root: &Node) -> (Node, Vec<Diagnostic>) {
        self.expand_tree_with(root, None, self.newest_pins())
            .joined()
    }

    /// [`expand_tree`](Self::expand_tree) at the library versions `pins` pin.
    pub fn expand_tree_pinned(&self, root: &Node, pins: &Pins) -> (Node, Vec<Diagnostic>) {
        self.expand_tree_with(root, None, pins).joined()
    }

    /// [`expand_tree`](Self::expand_tree) for a deck whose own components are `deck`, at the
    /// library versions `pins` pin: a call of one of its components stands as what its design
    /// drew (`docs/design/component-model.md`, library components and document components).
    pub(crate) fn expand_tree_with(
        &self,
        root: &Node,
        deck: Option<&DeckComponents>,
        pins: &Pins,
    ) -> ExpandedTree {
        let mut findings = Vec::new();
        let palettes = Palettes::of(root);
        let (structure, checks) = DeckStructure::gathered(self, root, &mut Facts::of);
        let scope = Scope::of(&palettes, &structure, deck, pins);
        self.check_children(root, &mut findings, scope);
        let out = self
            .expand_node(root.clone(), &mut findings, scope)
            .unwrap_or_else(|| Node::new(root.component.clone()));
        ExpandedTree {
            root: out,
            findings,
            structure: checks.findings(&structure),
        }
    }

    /// Every child that a component with a record of its own children does not take,
    /// through `node`'s tree: `child-not-allowed` at the child, `text-not-allowed` at the
    /// parent. A library component's expansion and an effect read their children as data,
    /// and a structure component's builder takes the children it knows, so no writer sees a
    /// child they leave out. Left to where they are written: a schema type's children (the
    /// element writer), the slotted structure components' (the builder, which names the
    /// wrappers that would take them) and an alternate content branch's, which take what
    /// the element they belong to takes.
    fn check_children(&self, node: &Node, findings: &mut Vec<Diagnostic>, scope: Scope<'_>) {
        self.check_own_children(node, findings, scope);
        for child in &node.children {
            if let Child::Node(n) = child {
                self.check_children(n, findings, scope);
            }
        }
    }

    /// Whether `node` is a call of a deck design whose drawing a parent taking `accepted` takes:
    /// the build stands what the design drew in the call's place (`docs/design/component-model.md`,
    /// expansion and evaluation), so the parent judges the drawn elements, each a call of a
    /// deck design judged by its own drawing in turn. A drawing of no element or of text is the
    /// call's own to report ([`DeckComponents::splice`]).
    fn drawing_accepted(&self, node: &Node, accepted: &Accepted, scope: Scope<'_>) -> bool {
        scope.deck_call(self, node).is_some()
            && node.children.iter().all(|c| match c {
                Child::Node(n) => {
                    accepted.components.contains(&n.component)
                        || self.drawing_accepted(n, accepted, scope)
                }
                Child::Text(_) => true,
            })
    }

    /// [`check_children`](Self::check_children) for `node`'s own children, not theirs. The
    /// children of a deck component's call, and of a library tree design's call, are what its
    /// design drew, which no rule of the call's tag reads.
    fn check_own_children(&self, node: &Node, findings: &mut Vec<Diagnostic>, scope: Scope<'_>) {
        if scope
            .deck
            .is_some_and(|deck| deck.call_of(self, node).is_some())
            || self.is_drawn(node)
        {
            return;
        }
        let rule = self.children_of(&node.component);
        let checked = match rule {
            Some(ChildRule::Schema(_)) => false,
            Some(_) => {
                !SLOTTED.contains(&node.component.as_str())
                    && !BRANCHES.contains(&node.component.as_str())
            }
            None => is_effect(node),
        };
        // A tree design's call reaches no writer as itself: what it drew stands in its place,
        // so a parent whose children are not checked here refuses the call here. A slide
        // pattern is called in a slide alone.
        if !checked {
            for child in &node.children {
                if let Child::Node(n) = child
                    && self.is_drawn(n)
                    && !self
                        .accepted(&node.component)
                        .is_some_and(|a| a.components.contains(&n.component))
                {
                    findings.push(
                        Diagnostic::new(
                            Code::ChildNotAllowed,
                            format!("a {} does not take {}", node.component, n.component),
                        )
                        .actual(n.component.as_str())
                        .at(n),
                    );
                }
            }
        }
        if checked && !node.children.is_empty() {
            let accepted = self.accepted(&node.component).unwrap_or_default();
            for child in &node.children {
                match child {
                    Child::Node(n)
                        if !accepted.components.contains(&n.component)
                            && !self.drawing_accepted(n, &accepted, scope) =>
                    {
                        findings.push(
                            Diagnostic::new(
                                Code::ChildNotAllowed,
                                format!("a {} does not take {}", node.component, n.component),
                            )
                            .actual(n.component.as_str())
                            .expected(nearest(
                                &n.component,
                                accepted.components.iter().map(String::as_str),
                                5,
                            ))
                            .at(n),
                        );
                    }
                    Child::Text(t) if !accepted.text && !t.trim().is_empty() => {
                        findings.push(
                            Diagnostic::new(
                                Code::TextNotAllowed,
                                format!("a {} holds no text: {t:?}", node.component),
                            )
                            .at(node),
                        );
                    }
                    _ => {}
                }
            }
        }
    }

    /// [`expand_tree`](Registry::expand_tree) taking from `kept` the expansion of each
    /// grandchild of the root (a sectioned deck's slides, a master's layouts) written as the
    /// build before wrote it, with the findings its children's check and its expansion
    /// reported, and keeping this build's in it. A grandchild that shares its path with
    /// another (two siblings with one key) is expanded afresh and not kept. The findings come
    /// in `expand_tree`'s order: every child check first, in tree order, then every
    /// expansion's. The expanded nodes taken are lent to the tree returned;
    /// [`Expansions::keep`] gives them back once the build is done with it.
    ///
    /// The deck structure takes what each grandchild holds from its kept expansion when the
    /// grandchild is taken, and a grandchild is taken only while what its expansion read of
    /// the structure is the same in this build's.
    ///
    /// Run in steps (`typecore_registry::steps`): it yields after each grandchild it expands
    /// afresh. An expansion let go between its steps leaves nothing the next one takes.
    pub(crate) async fn expand_tree_reusing(
        &self,
        root: &Node,
        kept: &mut Expansions,
        unchanged: &WrittenMemo,
        deck: Option<&DeckComponents>,
        pins: &Pins,
    ) -> ExpandedTree {
        let previous = Previous {
            kept: std::mem::take(&mut kept.kept),
            unchanged,
            repointed: 0,
            replaced: Vec::new(),
        };
        kept.replaced.clear();
        kept.taken.clear();
        kept.whole_missed.clear();
        kept.fresh.clear();
        kept.loose.clear();
        kept.root_depth = None;
        kept.titles_read = None;
        if self.is_library(&root.component) || is_effect(root) {
            return self.expand_tree_with(root, deck, pins);
        }
        // The written-tree walk of this build found the shared paths already.
        let computed;
        let shared: &dyn Fn(&ElementPath) -> bool = if unchanged.builds > 0 {
            &|path| unchanged.shared.contains(path)
        } else {
            computed = shared_paths(root);
            &|path| computed.contains(path)
        };
        // A child of the root written as the build before wrote it, every grandchild under
        // it included, is taken whole where every grandchild's expansion still holds: what
        // it expanded to, its findings and the facts of its grandchildren. The deck's
        // components are part of what a whole child read.
        let print: Vec<[u8; 32]> = deck
            .map(|d| d.iter().filter_map(|c| d.fingerprint(&c.tag)).collect())
            .unwrap_or_default();
        // The whole children the build before kept stand where their children stood among
        // that build's root's children: each child of this root finds its own where the
        // written-tree walk found it stood, when that walk followed the build before.
        let mut before = WholeBefore {
            followed: (unchanged.builds > 0 && kept.whole_build + 1 == unchanged.builds)
                .then_some(unchanged),
            slots: std::mem::take(&mut kept.whole),
            by_path: None,
        };
        if kept.print != print {
            before.slots.clear();
            kept.print = print;
        }
        // A structure only slides keeping their place in it changed is updated, not gathered.
        let updated = match kept.structure.take() {
            Some(memo) => memo.updated(self, root).await,
            None => None,
        };
        let mut under_way = Expanding {
            previous,
            taken: Taken::default(),
            kept,
            found: Found::default(),
            shared,
        };
        // Each slide grandchild the build before expanded as it is written now is taken
        // here, with what it holds; the others' facts are gathered afresh.
        let (previous, taken) = (&mut under_way.previous, &mut under_way.taken);
        let memo = match updated {
            Some(memo) => memo,
            None => {
                // A whole child written otherwise now gives its grandchildren's expansions to
                // take one by one.
                for (at, n) in element_children(root).enumerate() {
                    if !unchanged.same_child(at)
                        && let Some(w) = before.take(at, n)
                    {
                        previous.kept.extend(w.entries);
                    }
                }
                StructureMemo::gathered(
                    self,
                    root,
                    &mut |g| {
                        if !keepable(g) || shared(&g.path) {
                            return Facts::of(g);
                        }
                        if let Some((k, expanded, moved)) = previous.take(g) {
                            let facts = k.facts.clone();
                            taken.kept.insert(g.path.clone(), (k, expanded, moved));
                            return facts;
                        }
                        let facts = Facts::of(g);
                        taken.fresh.insert(g.path.clone(), facts.clone());
                        facts
                    },
                    &mut |n| before.by_path(n).map(|w| Arc::clone(&w.facts)),
                )
            }
        };
        let structure = &memo.structure;
        let mut seen = HashSet::with_hasher(FastBuild::default());
        let palettes = Palettes::of(root);
        // With the palettes, the pins and every structure value as the last build had them,
        // a whole child written as before holds unless an expansion under it read a value of
        // the structure that changed.
        let settled = under_way
            .kept
            .settings
            .as_ref()
            .is_some_and(|(p, q)| *p == palettes && q == pins);
        if !settled {
            under_way.kept.settings = Some((palettes.clone(), pins.clone()));
        }
        let structure_same = memo.same;
        let scope = Scope::of(&palettes, structure, deck, pins).entering(root);
        self.check_own_children(root, &mut under_way.found.checks, scope);
        let mut out = shallow(root);
        under_way.kept.root_depth = Some(root.path.0.len());
        // The whole children of this build, each where its child stands among the root's
        // element children.
        let mut whole_now: Vec<Option<WholeChild>> = Vec::with_capacity(before.slots.len());
        let mut at = 0;
        for child in &root.children {
            match child {
                Child::Node(n) if !self.is_library(&n.component) && !is_effect(n) => {
                    let here = at;
                    at += 1;
                    // A path names the child alone: as the written-tree walk found, where it
                    // followed the build before.
                    let single = match before.followed {
                        Some(written) => written.child(here).single,
                        None => seen.insert(&n.path),
                    };
                    // A whole child written otherwise now gives its grandchildren's
                    // expansions to take one by one, as does one that holds no longer.
                    let same = unchanged.same_child(here);
                    let Expanding {
                        previous,
                        kept,
                        found,
                        ..
                    } = &mut under_way;
                    if !same {
                        if let Some(w) = before.take(here, n) {
                            previous.kept.extend(w.entries);
                        }
                    } else if let Some(w) = before.get_mut(here, n) {
                        let quick = settled && (structure_same || !w.reads_structure);
                        if single && (quick || whole_holds(w, n, scope.entering(n))) {
                            // A child the written-tree walk found the same though it is not the
                            // node kept gives its grandchildren's entries the nodes it holds.
                            if unchanged.child(here).repointed {
                                kept.repointed += w.repoint(n);
                            }
                            found.checks.extend(w.checks.iter().cloned());
                            found.expansions.extend(w.findings.iter().cloned());
                            kept.reused += w.entries.len() as u64;
                            out.children.push(Child::Node(w.inner.clone()));
                            whole_now.push(before.take(here, n));
                            continue;
                        }
                        if let Some(w) = before.take(here, n) {
                            previous.kept.extend(w.entries);
                        }
                    }
                    let (inner, made) = self
                        .expand_root_child(n, single, &mut under_way, scope)
                        .await;
                    whole_now.push(match made {
                        Made::Whole(whole) => Some(whole),
                        Made::Loose(loose) => {
                            under_way.kept.fresh.push(out.children.len());
                            under_way.kept.loose.insert(here, loose);
                            None
                        }
                    });
                    out.children.push(Child::Node(inner));
                }
                Child::Node(n) => {
                    at += 1;
                    whole_now.push(None);
                    let Expanding { kept, found, .. } = &mut under_way;
                    kept.whole_missed.insert(n.path.clone());
                    self.check_children(n, &mut found.checks, scope);
                    out.children.extend(
                        self.expand_child(Node::clone(n), &mut found.expansions, scope)
                            .into_iter()
                            .map(Child::from),
                    );
                }
                text => out.children.push(text.clone()),
            }
        }
        let Expanding {
            previous,
            kept,
            mut found,
            ..
        } = under_way;
        kept.under_whole = whole_now.iter().flatten().map(|w| w.entries.len()).sum();
        kept.whole = whole_now;
        kept.whole_build = unchanged.builds;
        kept.repointed += previous.repointed;
        kept.replaced = previous.left();
        let mut findings = found.checks;
        findings.append(&mut found.expansions);
        let checked = memo.findings.clone();
        kept.structure = Some(memo);
        ExpandedTree {
            root: out,
            findings,
            structure: checked,
        }
    }

    /// `n`, a child of the root, expanded in `scope`, the root's, each of its children taken
    /// from what `under_way` holds of the build before where it can be
    /// ([`Registry::expand_kept`]): what it expanded to, and what is kept of it, whole where a
    /// path names it alone (`single`) and every one of its children is kept. Run in steps
    /// (`typecore_registry::steps`): it yields after each of its children it expands afresh.
    async fn expand_root_child(
        &self,
        n: &Node,
        single: bool,
        under_way: &mut Expanding<'_>,
        scope: Scope<'_>,
    ) -> (Shared, Made) {
        let Expanding {
            previous,
            taken,
            kept,
            found,
            shared,
        } = under_way;
        kept.whole_missed.insert(n.path.clone());
        let inside = scope.entering(n);
        let (checks, findings) = (found.checks.len(), found.expansions.len());
        self.check_own_children(n, &mut found.checks, scope);
        let own = found.checks[checks..].to_vec();
        // What the children expanded at every build read of the deck structure.
        let consulted = Cell::new(false);
        let reads = RefCell::new(StructureReads::default());
        let versions = RefCell::new(Versions::new());
        let noted = inside.noting(&consulted, &reads, &versions);
        let mut inner = shallow(n);
        // The grandchildren kept, with what they expanded to, while every one is.
        let mut whole: Option<Vec<(ElementPath, Node)>> =
            single.then(|| Vec::with_capacity(n.children.len()));
        for grandchild in &n.children {
            let reused = kept.reused;
            if let Child::Node(g) = grandchild
                && (self.is_drawn(g) || shared(&g.path) || !keepable(g))
            {
                whole = None;
            }
            match grandchild {
                Child::Node(g) if self.is_drawn(g) => {
                    self.check_children(g, &mut found.checks, inside);
                    inner.children.extend(
                        self.expand_child(Node::clone(g), &mut found.expansions, noted)
                            .into_iter()
                            .map(Child::from),
                    );
                }
                Child::Node(g) if shared(&g.path) => {
                    kept.expanded += 1;
                    self.check_children(g, &mut found.checks, inside);
                    inner.children.extend(
                        self.expand_node(Node::clone(g), &mut found.expansions, noted)
                            .map(Child::from),
                    );
                }
                Child::Node(g) => {
                    // An effect is expanded at every build too, and reads through its scope.
                    let scope = if keepable(g) { inside } else { noted };
                    let expanded = self.expand_kept(g, previous, taken, kept, found, scope);
                    match (&expanded, whole.as_mut()) {
                        (Some(e), Some(w)) => w.push((g.path.clone(), e.clone())),
                        _ => whole = None,
                    }
                    inner.children.extend(expanded.map(Child::from));
                }
                text => inner.children.push(text.clone()),
            }
            if kept.reused == reused {
                yield_now().await;
            }
        }
        let inner = Shared::from(inner);
        let entries: Option<Vec<(ElementPath, KeptExpansion)>> = whole.and_then(|kept_whole| {
            kept_whole
                .into_iter()
                .map(|(path, expanded)| {
                    let mut entry = kept.kept.remove(&path)?;
                    entry.expanded = Some(expanded);
                    Some((path, entry))
                })
                .collect()
        });
        let made = match entries {
            Some(entries) => Made::Whole(WholeChild::of(inner.clone(), own, entries)),
            None => Made::Loose(Loose {
                checks: found.checks[checks..].to_vec(),
                findings: found.expansions[findings..].to_vec(),
                reads: reads.into_inner(),
            }),
        };
        (inner, made)
    }

    /// One grandchild of the root expanded in `scope`, from `previous` (or `taken`, where
    /// the deck structure took it) where it was written as the build before wrote it, apart
    /// from where (a line added above its call moves every position in it), and, if its
    /// expansion read the palette of its master, that palette is the one it stands on now,
    /// what it read of the deck structure is the same, and the library versions it took are the
    /// ones the deck pins now.
    fn expand_kept(
        &self,
        node: &Node,
        previous: &mut Previous<'_>,
        taken: &mut Taken,
        kept: &mut Expansions,
        found: &mut Found,
        scope: Scope<'_>,
    ) -> Option<Node> {
        kept.visited += 1;
        if !keepable(node) {
            kept.expanded += 1;
            self.check_children(node, &mut found.checks, scope);
            return self.expand_node(node.clone(), &mut found.expansions, scope);
        }
        let standing = scope.entering(node);
        let palette = standing.palette;
        let candidate = match taken.kept.remove(&node.path) {
            Some(t) => Some(t),
            None => previous.take(node),
        };
        if let Some((mut k, expanded, moved)) = candidate {
            if (!k.consulted || k.palette == palette)
                && standing
                    .structure
                    .is_none_or(|s| k.reads.hold_in(s, standing.here))
                && k.asked.iter().all(|(tag, fingerprint)| {
                    scope.deck.and_then(|d| d.fingerprint(tag)) == Some(*fingerprint)
                })
                && k.versions
                    .iter()
                    .all(|(key, v)| scope.pins.version_of(key) == *v)
            {
                found.checks.extend(k.checks.iter().cloned());
                found.expansions.extend(k.findings.iter().cloned());
                kept.reused += 1;
                if moved {
                    kept.moved += 1;
                } else {
                    kept.taken.insert(node.path.clone());
                }
                kept.kept.insert(node.path.clone(), k);
                return Some(expanded);
            }
            k.expanded = Some(expanded);
            previous.replaced.push(Arc::new(k));
        }
        let checks = found.checks.len();
        self.check_children(node, &mut found.checks, scope);
        let start = found.expansions.len();
        let consulted = Cell::new(false);
        let reads = RefCell::new(StructureReads::default());
        let asked = RefCell::new(BTreeSet::new());
        let versions = RefCell::new(Versions::new());
        let expanded = self.expand_node(
            node.clone(),
            &mut found.expansions,
            scope.noting(&consulted, &reads, &versions).asking(&asked),
        )?;
        kept.expanded += 1;
        let facts = taken
            .fresh
            .remove(&node.path)
            .unwrap_or_else(|| Facts::of(node));
        kept.kept.insert(
            node.path.clone(),
            KeptExpansion {
                written: node.clone(),
                // A library call's expansion stands where its design put it, which need not
                // be the call's path [`Expansions::keep`] finds it by, so it is kept here.
                expanded: self.is_library(&node.component).then(|| expanded.clone()),
                checks: found.checks[checks..].to_vec(),
                findings: found.expansions[start..].to_vec(),
                palette,
                consulted: consulted.get(),
                asked: asked
                    .into_inner()
                    .into_iter()
                    .filter_map(|tag| {
                        let fingerprint = scope.deck?.fingerprint(&tag)?;
                        Some((tag, fingerprint))
                    })
                    .collect(),
                reads: reads.into_inner(),
                versions: versions.into_inner(),
                facts,
            },
        );
        Some(expanded)
    }

    fn expand_node(
        &self,
        node: Node,
        findings: &mut Vec<Diagnostic>,
        scope: Scope<'_>,
    ) -> Option<Node> {
        if scope.deck_call(self, &node).is_some() {
            // Where one node stands, a deck design draws one element.
            let site = node.clone();
            let mut drawn = self.expand_child(node, findings, scope);
            return match drawn.len() {
                0 => None,
                1 => drawn.pop(),
                n => {
                    findings.push(
                        Diagnostic::new(
                            Code::LibraryInvalid,
                            format!(
                                "<{}> draws {n} elements where one element stands",
                                site.component
                            ),
                        )
                        .at(&site),
                    );
                    None
                }
            };
        }
        let mut node = if self.is_library(&node.component) && !is_effect(&node) {
            match self.expand_in(&node, scope) {
                Ok(n) => {
                    findings.extend(self.design_notes(&node, scope.pins));
                    if node.component == "Agenda" {
                        findings.extend(structure::agenda_notes(&node, scope));
                    }
                    n
                }
                Err(mut f) => {
                    // The designs a call may name are the deck's too.
                    if f.code == Code::DesignUnknown
                        && let Some(deck) = scope.deck.filter(|d| d.get(&node.component).is_some())
                    {
                        f.expected = deck.design_ids(self, &node.component);
                    }
                    findings.push(*f);
                    return None;
                }
            }
        } else {
            node
        };
        node.props = strip_nulls(node.props);
        let inside = scope.entering(&node);
        let children = std::mem::take(&mut node.children);
        node.children = children
            .into_iter()
            .flat_map(|c| match c {
                Child::Node(n) => self
                    .expand_child(n.into_inner(), findings, inside)
                    .into_iter()
                    .map(Child::from)
                    .collect(),
                text => vec![text],
            })
            .collect();
        Some(node)
    }

    /// `node` expanded where it stands among its parent's children: a call of a deck design or
    /// of a library tree design is what its design drew, each element expanded in turn, so a
    /// design draws as many elements as it writes; any other node is
    /// [`expand_node`](Self::expand_node)'s.
    fn expand_child(
        &self,
        node: Node,
        findings: &mut Vec<Diagnostic>,
        scope: Scope<'_>,
    ) -> Vec<Node> {
        let Some((deck, design)) = scope.deck_call(self, &node) else {
            // A call of a library tree design is every root the JSX runtime drew for it.
            return match self.drawn(&node, scope) {
                Some(Ok(roots)) => {
                    findings.extend(self.design_notes(&node, scope.pins));
                    roots
                        .into_iter()
                        .flat_map(|n| self.expand_child(n, findings, scope))
                        .collect()
                }
                // A design the call cannot name is the expansion's to report, with the
                // deck's designs among those it may name.
                Some(Err(_)) | None => self
                    .expand_node(node, findings, scope)
                    .into_iter()
                    .collect(),
            };
        };
        let tag = node.component.as_str();
        scope.read_versions(tag, &design);
        if let Some(needs) = deck.needs_contract(tag, &design, scope.pins.contract(tag)) {
            let pinned = scope.pins.contract(tag);
            findings.push(
                Diagnostic::new(
                    Code::DesignNeedsContract,
                    format!(
                        "design {design} of {tag} needs contract version {needs}, and the deck pins version {pinned}"
                    ),
                )
                .prop(DESIGN_PROP)
                .actual(pinned.to_string())
                .expected([needs.to_string()])
                .at(&node),
            );
            return Vec::new();
        }
        match deck.splice(self, &node, &design) {
            Ok(Spliced::Drawn { nodes, note }) => {
                findings.extend(note);
                nodes
                    .into_iter()
                    .flat_map(|n| self.expand_child(n, findings, scope))
                    .collect()
            }
            Ok(Spliced::Library { call, note }) => {
                findings.extend(note);
                match self.expand_in(&call, scope) {
                    Ok(n) => self.expand_node(n, findings, scope).into_iter().collect(),
                    Err(f) => {
                        findings.push(*f);
                        Vec::new()
                    }
                }
            }
            Err(f) => {
                findings.push(*f);
                Vec::new()
            }
        }
    }

    /// Whether `node` is a call of a tree design: its children are what the JSX runtime drew
    /// for it, which the build puts where the call stands, not children an author wrote. The
    /// children an author writes in such a call are the design's to place, and `tsc` checks
    /// them against the tag's declaration. Every version of a design is of one form (the
    /// package refuses another), so the newest versions answer for any the deck pins.
    pub fn is_drawn(&self, node: &Node) -> bool {
        matches!(self.chosen(node, self.newest_pins()), Some(Ok(c)) if c.expansion.is_none())
    }

    /// What the JSX runtime drew for a call of a tree design: the call's children, the
    /// call's layout props given to its one root. `None` for a node that is no call of a tree
    /// design; a prop the design does not take is `prop-unknown` at the call, as for a native
    /// design, and layout props on a call that drew more than one root are `library-invalid`.
    /// The contract and design are the versions `scope` pins.
    fn drawn(&self, call: &Node, scope: Scope<'_>) -> Option<Result<Vec<Node>, Box<Diagnostic>>> {
        let chosen = match self.pinned_chosen(call, scope)? {
            Ok(c) if c.expansion.is_none() => c,
            Ok(_) => return None,
            Err(e) => return Some(Err(e)),
        };
        Some(self.drawn_by(call, &chosen))
    }

    fn drawn_by(
        &self,
        call: &Node,
        chosen: &designs::Chosen,
    ) -> Result<Vec<Node>, Box<Diagnostic>> {
        let takes = chosen.takes(self.alias(&call.component).is_some());
        let layout_names = record(&call.component)
            .map(layout_props)
            .unwrap_or_default();
        let mut layout = BTreeMap::new();
        for (k, v) in &call.props {
            if takes.contains(&k.as_str()) {
                continue;
            }
            if !layout_names.contains(&k.as_str()) {
                let hint = match self.design_taking(chosen, k) {
                    Some(other) => format!(
                        "; {k} is a design setting of design {other}, not of {}",
                        chosen.design.id
                    ),
                    None => String::new(),
                };
                let offered = takes.iter().chain(&layout_names).copied();
                return Err(Box::new(
                    Diagnostic::new(
                        Code::PropUnknown,
                        format!("<{}> has no prop {k}{hint}", call.component),
                    )
                    .prop(k.as_str())
                    .expected(nearest(k, offered, 5))
                    .at(call),
                ));
            }
            if *v != Prop::Null {
                layout.insert(k.clone(), v.clone());
            }
        }
        let mut roots: Vec<Node> = call
            .children
            .iter()
            .filter_map(|c| match c {
                Child::Node(n) => Some(Node::clone(n)),
                Child::Text(_) => None,
            })
            .collect();
        if !layout.is_empty() {
            match roots.as_mut_slice() {
                [root] => {
                    root.props.extend(layout);
                    if root.key.is_none() {
                        root.key = call.key.clone();
                    }
                }
                _ => {
                    return Err(Box::new(
                        Diagnostic::new(
                            Code::LibraryInvalid,
                            format!(
                                "<{}> draws {} elements and takes no layout props",
                                call.component,
                                roots.len()
                            ),
                        )
                        .at(call),
                    ));
                }
            }
        }
        Ok(roots)
    }
}

/// Whether a grandchild of the root keeps its expansion between builds: an effect and a
/// node with no path are expanded afresh.
fn keepable(node: &Node) -> bool {
    !(is_effect(node) || node.path.is_empty())
}

/// The expansions the build before kept, with the grandchildren of the root written as that
/// build wrote them ([`WrittenMemo::same`]).
struct Previous<'a> {
    kept: PathMap<KeptExpansion>,
    unchanged: &'a WrittenMemo,
    /// The entries taken that took the node written now in place of an equal one.
    repointed: u64,
    /// The entries this build takes nothing from.
    replaced: Vec<Arc<KeptExpansion>>,
}

impl Previous<'_> {
    /// The kept expansion at `node`'s path taken out, with what it expands `node` to and
    /// whether its positions moved ([`KeptExpansion::take`]). An entry under a grandchild
    /// found the same node by node takes `node` as its written node
    /// ([`WrittenMemo::repointed_under`]), so it holds the tree of this build alone.
    fn take(&mut self, node: &Node) -> Option<(KeptExpansion, Node, bool)> {
        let mut k = self.kept.remove(&node.path)?;
        let Some((expanded, moved)) = k.take(node, self.unchanged.same(&node.path)) else {
            self.replaced.push(Arc::new(k));
            return None;
        };
        if !moved && self.unchanged.repointed_under(&node.path) {
            k.written = node.clone();
            self.repointed += 1;
        }
        Some((k, expanded, moved))
    }

    /// The entries the build took nothing from, once it is done.
    fn left(self) -> Vec<Arc<KeptExpansion>> {
        let mut replaced = self.replaced;
        replaced.extend(self.kept.into_values().map(Arc::new));
        replaced
    }
}

/// The expansion of a tree under way: what the build before kept to take from, what this
/// build keeps, and what it found so far.
struct Expanding<'a> {
    previous: Previous<'a>,
    taken: Taken,
    kept: &'a mut Expansions,
    found: Found,
    /// Whether two or more grandchildren of the root stand at a path.
    shared: &'a dyn Fn(&ElementPath) -> bool,
}

/// What a build keeps of a child of the root it expanded.
enum Made {
    Whole(WholeChild),
    Loose(Loose),
}

/// What the last build found of a child of the root that holds a grandchild it did not keep: a
/// call of a tree design, an effect, or one of two that share a path.
#[derive(Debug, Clone)]
struct Loose {
    /// What checking its children and theirs found, and what expanding them found, in order.
    checks: Vec<Diagnostic>,
    findings: Vec<Diagnostic>,
    /// What the expansions of the grandchildren that are not kept read of the deck structure.
    reads: StructureReads,
}

/// A child of the root as the last build expanded it, every grandchild of it kept: what it
/// expanded to, what checking its own children found, and each grandchild's expansion by
/// path, in order.
#[derive(Debug, Clone)]
struct WholeChild {
    inner: Shared,
    entries: Vec<(ElementPath, KeptExpansion)>,
    /// Each grandchild's facts, in order.
    facts: Arc<Vec<Facts>>,
    /// Whether an expansion under it read the deck structure.
    reads_structure: bool,
    /// What checking its own children found.
    own: Vec<Diagnostic>,
    /// What checking its children and theirs found, and what expanding them found, in order.
    checks: Vec<Diagnostic>,
    findings: Vec<Diagnostic>,
}

impl WholeChild {
    /// The child that expanded to `inner` from `entries`, checking whose own children found
    /// `own`.
    fn of(inner: Shared, own: Vec<Diagnostic>, entries: Vec<(ElementPath, KeptExpansion)>) -> Self {
        let kept = || entries.iter().map(|(_, e)| e);
        WholeChild {
            facts: Arc::new(kept().map(|e| e.facts.clone()).collect()),
            reads_structure: kept().any(|e| !e.reads.is_empty()),
            checks: own
                .iter()
                .chain(kept().flat_map(|e| &e.checks))
                .cloned()
                .collect(),
            findings: kept().flat_map(|e| &e.findings).cloned().collect(),
            own,
            inner,
            entries,
        }
    }

    /// Gives each entry the grandchild of `child` at its path as its written node: `child`
    /// is written as the one kept, though it is not that node. Answers the entries given.
    fn repoint(&mut self, child: &Node) -> u64 {
        let mut given = 0;
        let mut at: PathMap<&Node> = PathMap::default();
        for g in child.children.iter() {
            if let Child::Node(g) = g {
                at.insert(g.path.clone(), g);
            }
        }
        for (path, entry) in &mut self.entries {
            if let Some(g) = at.get(path) {
                entry.written = Node::clone(g);
                given += 1;
            }
        }
        given
    }
}

/// The whole children the build before kept ([`Expansions::whole`]), each found for a child
/// of the root of the build in progress.
struct WholeBefore<'a> {
    /// The written-tree walk of the build in progress, when it followed the build the whole
    /// children were kept in: it found where each child stood among that build's children.
    followed: Option<&'a WrittenMemo>,
    slots: Vec<Option<WholeChild>>,
    /// Where each whole child stands among `slots`, by path, made when one is sought by path.
    by_path: Option<PathMap<usize>>,
}

impl WholeBefore<'_> {
    /// Where the whole child kept for `child`, the element child of the root at `at`, stands:
    /// where the written-tree walk found the child stood, or, for a child it found no kept
    /// child for (one it did not keep, as after a change of the lint profiles), by path.
    fn slot(&mut self, at: usize, child: &Node) -> Option<usize> {
        match self.followed.and_then(|written| written.child(at).from) {
            Some(from) => Some(from),
            None => self.sought(child),
        }
    }

    /// Where the whole child kept at `child`'s path stands.
    fn sought(&mut self, child: &Node) -> Option<usize> {
        let slots = &self.slots;
        self.by_path
            .get_or_insert_with(|| {
                slots
                    .iter()
                    .enumerate()
                    .filter_map(|(i, w)| Some((w.as_ref()?.inner.path.clone(), i)))
                    .collect()
            })
            .get(&child.path)
            .copied()
    }

    fn get_mut(&mut self, at: usize, child: &Node) -> Option<&mut WholeChild> {
        let slot = self.slot(at, child)?;
        self.slots.get_mut(slot)?.as_mut()
    }

    fn take(&mut self, at: usize, child: &Node) -> Option<WholeChild> {
        let slot = self.slot(at, child)?;
        self.slots.get_mut(slot)?.take()
    }

    /// The whole child kept at `child`'s path, whatever its place.
    fn by_path(&mut self, child: &Node) -> Option<&WholeChild> {
        let slot = self.sought(child)?;
        self.slots.get(slot)?.as_ref()
    }
}

/// The element children of `node`, in order.
fn element_children(node: &Node) -> impl Iterator<Item = &Node> {
    node.children.iter().filter_map(|c| match c {
        Child::Node(n) => Some(&**n),
        Child::Text(_) => None,
    })
}

/// Whether every grandchild expansion of `whole` holds for `child`, written as before, where
/// it stands in `inside`: what each read of its master's palette, the deck structure, the
/// deck's components and the pinned versions answers the same.
fn whole_holds(whole: &WholeChild, child: &Node, inside: Scope<'_>) -> bool {
    let grandchildren = child.children.iter().filter_map(|c| match c {
        Child::Node(g) => Some(g),
        Child::Text(_) => None,
    });
    let mut count = 0;
    for ((path, k), g) in whole.entries.iter().zip(grandchildren) {
        count += 1;
        let standing = inside.entering(g);
        if *path != g.path
            || k.consulted && k.palette != standing.palette
            || standing
                .structure
                .is_some_and(|s| !k.reads.hold_in(s, standing.here))
            || !k.asked.iter().all(|(tag, fingerprint)| {
                inside.deck.and_then(|d| d.fingerprint(tag)) == Some(*fingerprint)
            })
            || !k
                .versions
                .iter()
                .all(|(key, v)| inside.pins.version_of(key) == *v)
        {
            return false;
        }
    }
    count == whole.entries.len()
        && child
            .children
            .iter()
            .filter(|c| matches!(c, Child::Node(_)))
            .count()
            == count
}

/// The kept expansions the deck structure took, with what they expanded to and whether
/// their positions moved, and the facts it gathered afresh, by path.
#[derive(Default)]
struct Taken {
    kept: PathMap<(KeptExpansion, Node, bool)>,
    fresh: PathMap<Facts>,
}

/// The paths two or more grandchildren of `root` stand at (siblings that state one key),
/// whose expansions are not kept: a path names one kept expansion, and the nodes at a shared
/// one would take each other's.
pub(crate) fn shared_paths(root: &Node) -> HashSet<&ElementPath, FastBuild> {
    let mut seen = HashSet::with_hasher(FastBuild::default());
    let mut shared = HashSet::with_hasher(FastBuild::default());
    for child in &root.children {
        let Child::Node(n) = child else { continue };
        for grandchild in &n.children {
            if let Child::Node(g) = grandchild
                && !seen.insert(&g.path)
            {
                shared.insert(&g.path);
            }
        }
    }
    shared
}

/// The branches of an alternate content: their children are what the element the alternate
/// content stands in takes.
const BRANCHES: &[&str] = &["Choice", "Fallback"];

/// A node with its own props, nulls taken out, and no children.
fn shallow(node: &Node) -> Node {
    Node {
        component: node.component.clone(),
        key: node.key.clone(),
        props: strip_nulls(node.props.clone()),
        children: Vec::new().into(),
        source: node.source.clone(),
        call_stack: node.call_stack.clone(),
        path: node.path.clone(),
        map_items: node.map_items.clone(),
    }
}

/// The expansions of the root's grandchildren kept from the build before, by element path.
///
/// An expansion and the check of the children through a node's tree depend on the node
/// and, for a call that reads the palette of its master, on that palette, so a node equal to
/// the one the build before expanded at its path expands to what that build made of it, with
/// the findings it reported, while the palette the expansion read is the one it stands on. A
/// node equal to it apart from positions, with the same map items, expands to that tree and
/// those findings moved to where it stands now, since no expansion reads a position. Bound: one expansion per grandchild of the last build's root.
#[derive(Debug, Clone, Default)]
pub(crate) struct Expansions {
    kept: PathMap<KeptExpansion>,
    /// By the element children of the last build's root, in order: each child whose every
    /// grandchild was kept.
    whole: Vec<Option<WholeChild>>,
    /// How many grandchildren the whole children hold.
    under_whole: usize,
    /// The expansions kept of the build before the last that the last build took nothing from
    /// ([`Expansions::hold_replaced`]).
    replaced: Vec<Arc<KeptExpansion>>,
    /// What the last build found of the other children of its root that are no library call,
    /// by place among its element children.
    loose: BTreeMap<usize, Loose>,
    /// The written-tree walk's build (`WrittenMemo::builds`) `whole` stands in the order of.
    whole_build: u64,
    /// The children of the root of the build in progress not taken whole.
    whole_missed: PathSet,
    /// The depth of the root of the build in progress, while its children are taken whole.
    root_depth: Option<usize>,
    /// The children of the expanded root of the build in progress, by place, expanded anew
    /// with their grandchildren, whose expansions [`Expansions::keep`] takes back.
    fresh: Vec<usize>,
    /// The fingerprints of the deck's components the whole children were expanded with.
    print: Vec<[u8; 32]>,
    /// The paths whose expansion the build in progress took from the build before.
    taken: PathSet,
    /// The deck structure the last build gathered.
    structure: Option<StructureMemo>,
    /// The masters' palettes and the pins the last build expanded with.
    settings: Option<(Palettes, Pins)>,
    /// The keys of the slides whose number and title an expansion kept here reads, gathered
    /// when an edit first changes a title and dropped by a build of the whole tree.
    titles_read: Option<HashSet<String>>,
    /// Grandchildren expanded so far.
    pub expanded: u64,
    /// Grandchildren taken from the build before so far.
    pub reused: u64,
    /// Grandchildren taken so far whose positions moved.
    pub moved: u64,
    /// Grandchildren visited one by one so far, expanded or taken; a child taken whole
    /// visits none.
    pub visited: u64,
    /// Kept entries that took the grandchild written now as their written node in place of an
    /// equal one of a tree evaluated before, so far.
    pub repointed: u64,
}

#[derive(Debug, Clone)]
struct KeptExpansion {
    /// The node as written.
    written: Node,
    /// What it expanded to; `None` while the tree of the build in progress holds it.
    expanded: Option<Node>,
    /// What checking the children through its tree found.
    checks: Vec<Diagnostic>,
    /// What expanding it found.
    findings: Vec<Diagnostic>,
    /// The palette of the master it stood on, and whether its expansion read that palette:
    /// it is taken again only while the palette it read is the one it stands on.
    palette: Option<Palette>,
    consulted: bool,
    /// The deck components its expansion asked for, with the fingerprint of their records:
    /// it is taken again only while each record is as it read it.
    asked: Vec<(String, [u8; 32])>,
    /// What its expansion read of the deck structure: it is taken again only while each
    /// value answers the same.
    reads: StructureReads,
    /// What it holds that the deck structure reads.
    facts: Facts,
    /// The versions of the library contracts and designs its expansion took, by pin key: it
    /// is taken again only while the deck pins the same ones.
    versions: Versions,
}

impl KeptExpansion {
    /// The expansion, taken out, for `node`, the node written now, with whether its
    /// positions moved: as it was for a node equal to the one written before (`unchanged`
    /// when that is known already), and put where
    /// `node` stands for one equal apart from positions; `None` for any other node, for one
    /// whose positions have no single move, and for one with a finding that carries a fix
    /// (whose edits name columns of the text as it was), which leave the expansion to be made
    /// again.
    fn take(&mut self, node: &Node, unchanged: bool) -> Option<(Node, bool)> {
        let moves = if unchanged {
            None
        } else {
            Moves::between_items(&self.written, node)?
        };
        let Some(moves) = moves else {
            return Some((self.expanded.take()?, false));
        };
        let mut expanded = self.expanded.take()?;
        let checks = self
            .checks
            .iter()
            .map(|d| moves.diagnostic(d))
            .collect::<Option<Vec<_>>>()?;
        let findings = self
            .findings
            .iter()
            .map(|d| moves.diagnostic(d))
            .collect::<Option<Vec<_>>>()?;
        if !moves.node(&mut expanded) || !moves.node(&mut self.written) {
            return None;
        }
        debug_assert!(
            self.written == *node,
            "the written node moved to the one written now"
        );
        self.checks = checks;
        self.findings = findings;
        Some((expanded, true))
    }
}

/// The findings of one [`Registry::expand_tree_reusing`], in the two runs `expand_tree`
/// reports them in.
#[derive(Default)]
struct Found {
    checks: Vec<Diagnostic>,
    expansions: Vec<Diagnostic>,
}

impl Expansions {
    /// The expansions kept.
    pub(crate) fn held(&self) -> usize {
        self.kept.len() + self.under_whole
    }

    /// Hands `replaced` the expansions of the build before the last that the last build took
    /// nothing from.
    pub(crate) fn hold_replaced(&mut self, replaced: &mut Replaced) {
        replaced.list(&std::mem::take(&mut self.replaced), &[], None);
    }

    /// The deck structure the last build expanded with.
    pub(crate) fn structure(&self) -> Option<&DeckStructure> {
        self.structure.as_ref().map(|memo| &memo.structure)
    }

    /// Whether the build in progress took the expansion at `path` from the build before:
    /// the node there is the one the build before expanded there.
    pub(crate) fn taken(&self, path: &ElementPath) -> bool {
        // A path one step below the root's is a child of the root: taken whole unless missed.
        let whole = |child: &[PathStep]| {
            self.root_depth
                .is_some_and(|depth| child.len() == depth + 1 && !self.whole_missed.contains(child))
        };
        self.taken.contains(path)
            || whole(&path.0)
            || path.0.split_last().is_some_and(|(_, child)| whole(child))
    }

    /// Takes back the expanded grandchildren of `root`, the tree
    /// [`Registry::expand_tree_reusing`] returned, for the next build to take.
    pub(crate) fn keep(&mut self, root: &Node) {
        // A whole child keeps its grandchildren's expansions in `whole`: only the children
        // expanded anew without one hold expansions to take back.
        for at in std::mem::take(&mut self.fresh) {
            let Some(Child::Node(n)) = root.children.get(at) else {
                continue;
            };
            self.keep_under(n);
        }
        self.kept.retain(|_, k| k.expanded.is_some());
    }

    /// Takes back the expanded children of `n`, a child of the expanded root.
    fn keep_under(&mut self, n: &Node) {
        for grandchild in n.children.iter() {
            let Child::Node(g) = grandchild else { continue };
            if let Some(k) = self.kept.get_mut(&g.path)
                && k.expanded.is_none()
            {
                k.expanded = Some(Node::clone(g));
            }
        }
    }
}

/// Whether a node is one of `Animate`'s effects, which `Animate` reads as data.
fn is_effect(node: &Node) -> bool {
    animate::is_effect(&node.component)
}

/// Puts every node of an expansion that was made without a position where the call was
/// written, with the call's stack, as a function component's elements stand where it was
/// called.
fn stand_at(node: &mut Node, call: &Node) {
    if node.source.is_none() {
        node.source = call.source.clone();
        node.call_stack = call.call_stack.clone();
        node.map_items = call.map_items.clone();
        node.path = call.path.clone();
    }
    for child in &mut node.children {
        if let Child::Node(n) = child {
            stand_at(n, call);
        }
    }
}

/// A node of `component` with `props` and `children`.
pub(crate) fn node(component: &str, props: BTreeMap<String, Prop>, children: Vec<Child>) -> Node {
    Node {
        component: component.to_string(),
        key: None,
        props,
        children: children.into(),
        source: None,
        call_stack: Vec::new(),
        path: ElementPath::default(),
        map_items: Vec::new(),
    }
}

/// An object prop from `(name, value)` pairs.
pub(crate) fn obj<const N: usize>(entries: [(&str, Prop); N]) -> Prop {
    typecore_registry::node::object(entries)
}

pub(crate) fn num(n: f64) -> Prop {
    Prop::Number(n)
}

pub(crate) fn text(s: &str) -> Prop {
    Prop::String(s.to_string())
}

/// `{ val: value }`, the shape of most chart and timing elements.
pub(crate) fn val(value: Prop) -> Prop {
    obj([("val", value)])
}
