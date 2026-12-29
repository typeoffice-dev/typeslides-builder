//! Component metadata: one record per component, the single source the declarations,
//! the catalog, the child rules and the builder's structure children are made from
//! (`docs/design/agent-authoring.md`, component metadata).
//!
//! The authoring and preserved components are `const` tables in [`structure`] and
//! [`library`]; a primitive's record is made from its binding and the override table in
//! [`primitives`], so it covers every model type.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use crate::Registry;
use crate::boxes;
use crate::contract::Level;
use crate::library::generated;
use typecore_registry::layout::BOX;
use typecore_registry::node::Child;
use typecore_registry::queries::{Accepted, ProductQueries};

mod effect_props;
pub(crate) mod library;
mod primitives;
pub(crate) mod structure;
mod values;

pub(crate) use effect_props::{BUILD_PROPS, EFFECT_PROPS};
pub use primitives::{AREAS, Area};
pub use structure::ANY_FIELD;

/// Which entry point a component is exported from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// `@typeslides/components`.
    Authoring,
    /// `@typeslides/components/primitives/<area>`.
    Primitive,
    /// `@typeslides/components/preserved`.
    Preserved,
}

impl Tier {
    pub fn as_str(self) -> &'static str {
        match self {
            Tier::Authoring => "authoring",
            Tier::Primitive => "primitive",
            Tier::Preserved => "preserved",
        }
    }
}

/// What groups components in the index and in completion lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Structure,
    Layout,
    Text,
    List,
    Table,
    Chart,
    Media,
    Shape,
    Animation,
    Comment,
    Diagram,
    /// A slide pattern: a contract of the slide level, called once in a `Slide`.
    Pattern,
    Preserved,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Structure => "structure",
            Category::Layout => "layout",
            Category::Text => "text",
            Category::List => "list",
            Category::Table => "table",
            Category::Chart => "chart",
            Category::Media => "media",
            Category::Shape => "shape",
            Category::Animation => "animation",
            Category::Comment => "comment",
            Category::Diagram => "diagram",
            Category::Pattern => "pattern",
            Category::Preserved => "preserved",
        }
    }
}

/// When to choose a component, and which to choose instead when it does not fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guidance {
    /// When this component is the one to write.
    pub use_when: &'static str,
    /// `(situation, component)`: the component to write instead in that situation.
    pub instead: &'static [(&'static str, &'static str)],
}

/// What a slot takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Accept {
    /// The component of this name, or a library component that expands to it.
    Component(&'static str),
    /// A child that fills a field of this complex type (a slide's timing, its transition).
    Fields(&'static str),
    /// Every element of a shape tree the deck builder lays out: what `p:CT_GroupShape` takes,
    /// the components lifted into a graphic frame, and `Box`.
    ShapeTree,
    /// A shape tree no `Box` is laid out in (a notes page's, a handout's): `ShapeTree` without
    /// `Box`.
    UnlaidShapeTree,
    /// What a `Box` lays out: the shape-tree elements that write a shape, a picture, a
    /// graphic frame, a connector or a group, and `Box`.
    LaidOut,
    /// The effect components `Animate` plays.
    Effects,
    /// Text.
    Text,
    /// What the parent the component stands in takes: a component that keeps or drops its
    /// children (`Variant`). The variant selection resolves it into its parent's children
    /// before the build reads the tree, so no rule names it as a child.
    Parent,
}

/// One named place among a component's children.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub name: &'static str,
    pub accept: &'static [Accept],
    pub min: u32,
    /// `None` when the slot takes any number.
    pub max: Option<u32>,
    pub description: &'static str,
}

/// The children a component takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChildRule {
    /// What the element writer takes for this complex type.
    Schema(&'static str),
    /// The declared slots, in the order the builder looks at them.
    Slots(&'static [Slot]),
    /// Text only.
    Text,
    /// No children.
    None,
}

/// A TypeScript type, as the declarations write it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TsType {
    /// A type by name: a primitive (`string`) or one of the declared helper types
    /// (`Frame`, `Length`, `ListItem`).
    Name(&'static str),
    /// A union of string literals.
    Literals(&'static [&'static str]),
    Array(&'static TsType),
    Object(&'static [ObjectField]),
    Union(&'static [TsType]),
    /// The props of a complex type's component.
    Props(&'static str),
    /// The props of a complex type's component without the named ones.
    PropsOmit(&'static str, &'static [&'static str]),
    /// One prop's type of a complex type's component.
    PropOf(&'static str, &'static str),
    /// The props of a complex type's component as a library component's residue: any of
    /// them, at any depth, `null` deleting the value it lands on.
    Residue(&'static str),
}

/// One field of an object type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectField {
    pub name: &'static str,
    pub optional: bool,
    pub ty: TsType,
}

/// How prominent a prop is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropGroup {
    Required,
    Common,
    Advanced,
}

impl PropGroup {
    pub fn as_str(self) -> &'static str {
        match self {
            PropGroup::Required => "required",
            PropGroup::Common => "common",
            PropGroup::Advanced => "advanced",
        }
    }
}

/// The unit of a prop's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Length,
    FontSize,
    Percent,
    Angle,
    Seconds,
    Count,
}

impl Unit {
    /// Every unit: the closed list a screen that labels units covers.
    pub const ALL: &'static [Unit] = &[
        Unit::Length,
        Unit::FontSize,
        Unit::Percent,
        Unit::Angle,
        Unit::Seconds,
        Unit::Count,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Unit::Length => "length",
            Unit::FontSize => "fontSize",
            Unit::Percent => "percent",
            Unit::Angle => "angle",
            Unit::Seconds => "seconds",
            Unit::Count => "count",
        }
    }
}

/// The inclusive range a number takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// Where the values a prop takes come from in a deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckValues {
    LayoutId,
    PlaceholderType,
    PlaceholderIdx,
    ShapeKey,
    SlideKey,
    ThemeColor,
    FontName,
}

impl DeckValues {
    pub fn as_str(self) -> &'static str {
        match self {
            DeckValues::LayoutId => "layoutId",
            DeckValues::PlaceholderType => "placeholderType",
            DeckValues::PlaceholderIdx => "placeholderIdx",
            DeckValues::ShapeKey => "shapeKey",
            DeckValues::SlideKey => "slideKey",
            DeckValues::ThemeColor => "themeColor",
            DeckValues::FontName => "fontName",
        }
    }
}

/// One declared prop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PropMeta {
    pub name: &'static str,
    pub ts: TsType,
    pub group: PropGroup,
    pub unit: Option<Unit>,
    pub range: Option<Range>,
    /// The value the component applies when the prop is absent, as JSON. Not the XSD
    /// default (`docs/design/components.md`, authored values and inheritance).
    pub default: Option<&'static str>,
    pub deck_values: Option<DeckValues>,
    /// Whether it holds what an import read, written back as it was: no author states it, and
    /// the authoring guide does not name it.
    pub imported: bool,
    pub description: &'static str,
}

impl PropMeta {
    /// A prop with only its name, type, group and description; the other fields are set
    /// with the builder methods below, so the tables stay readable.
    pub const fn new(
        name: &'static str,
        ts: TsType,
        group: PropGroup,
        description: &'static str,
    ) -> Self {
        PropMeta {
            name,
            ts,
            group,
            unit: None,
            range: None,
            default: None,
            deck_values: None,
            imported: false,
            description,
        }
    }

    pub const fn unit(mut self, unit: Unit) -> Self {
        self.unit = Some(unit);
        self
    }

    pub const fn range(mut self, min: Option<f64>, max: Option<f64>) -> Self {
        self.range = Some(Range { min, max });
        self
    }

    pub const fn default(mut self, json: &'static str) -> Self {
        self.default = Some(json);
        self
    }

    pub const fn deck(mut self, values: DeckValues) -> Self {
        self.deck_values = Some(values);
        self
    }

    pub const fn imported(mut self) -> Self {
        self.imported = true;
        self
    }
}

/// Where a component's prop list comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PropSource {
    /// The schema props of a complex type and its convenience props.
    Schema(&'static str),
    /// The declared list.
    Declared(&'static [PropMeta]),
    /// The declared list over a complex type's schema props, without `omit`.
    DeclaredOver {
        over: &'static str,
        omit: &'static [&'static str],
        declared: &'static [PropMeta],
    },
}

/// The layout props a component takes beside its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutProps {
    None,
    /// An element placed by a layout container (`LayoutItemProps`).
    Item,
    /// A layout container whose root is the slide (`LayoutContainerProps`).
    Container,
    /// `Box`: both.
    ContainerItem,
}

/// One component's metadata record.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentMeta {
    pub name: Cow<'static, str>,
    pub tier: Tier,
    pub category: Category,
    /// The `primitives/<area>` entry of a primitive; `None` for the other tiers.
    pub area: Option<Area>,
    pub summary: Cow<'static, str>,
    pub guidance: Option<Guidance>,
    pub children: ChildRule,
    pub props: PropSource,
    pub layout: LayoutProps,
    /// The component a library component expands to.
    pub expands_to: Option<&'static str>,
    /// `(prop path, JSON value)`: what a library component fixes in its expansion.
    pub fixes: &'static [(&'static str, &'static str)],
    /// Example files under the package: `catalog/examples/<name>.tsx` for every
    /// authoring component.
    pub examples: Vec<String>,
    pub related: &'static [&'static str],
    /// The complex type a primitive writes.
    pub ct: Option<&'static str>,
    /// The library contract a component tag names (`docs/design/component-model.md`).
    pub contract: Option<&'static str>,
    /// The component and design an alias tag names together.
    pub alias_of: Option<(&'static str, &'static str)>,
}

/// An authoring or preserved record as the `const` tables write it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Record {
    pub name: &'static str,
    pub tier: Tier,
    pub category: Category,
    pub area: Option<Area>,
    pub summary: &'static str,
    pub guidance: Option<Guidance>,
    pub children: ChildRule,
    pub props: PropSource,
    pub layout: LayoutProps,
    pub expands_to: Option<&'static str>,
    pub fixes: &'static [(&'static str, &'static str)],
    pub related: &'static [&'static str],
}

impl Record {
    fn meta(&self) -> ComponentMeta {
        ComponentMeta {
            name: Cow::Borrowed(self.name),
            tier: self.tier,
            category: self.category,
            area: self.area,
            summary: Cow::Borrowed(self.summary),
            guidance: self.guidance,
            children: self.children,
            props: self.props,
            layout: self.layout,
            expands_to: self.expands_to,
            fixes: self.fixes,
            examples: examples(self.tier, self.name),
            related: self.related,
            ct: None,
            contract: generated::CONTRACTS
                .iter()
                .find(|c| c.id == self.name)
                .map(|c| c.id),
            alias_of: generated::ALIASES
                .iter()
                .find(|a| a.tag == self.name)
                .map(|a| (a.component, a.design)),
        }
    }
}

/// The example files of a component: one per authoring component, named after it.
pub(crate) fn examples(tier: Tier, name: &str) -> Vec<String> {
    match tier {
        Tier::Authoring => vec![format!("catalog/examples/{name}.tsx")],
        Tier::Primitive | Tier::Preserved => Vec::new(),
    }
}

/// The library components' records of the presentation, for the library expansions, which
/// are the presentation's.
pub(crate) fn library_records() -> &'static [Record] {
    PRESENTATION_RECORDS.library
}

/// A product's component records beside its registration: its structure components, each
/// with the children it takes, in the order the registry lists them, and its library
/// components with their contracts, designs and expansions.
#[derive(Debug, Clone, Copy)]
pub struct ProductRecords {
    pub structure: &'static [Record],
    pub library: &'static [Record],
}

/// A presentation's component records.
pub const PRESENTATION_RECORDS: ProductRecords = ProductRecords {
    structure: structure::RECORDS,
    library: library::RECORDS,
};

/// What is wrong with a product's records ([`ProductRecords::check`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsError {
    /// Two structure components, or a structure and a library component, share a name.
    DuplicateComponent(&'static str),
}

impl fmt::Display for RecordsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecordsError::DuplicateComponent(name) => {
                write!(f, "two components are named {name:?}")
            }
        }
    }
}

impl Error for RecordsError {}

impl ProductRecords {
    /// Whether no two of the records share a name. A product calls it in a test.
    pub fn check(&self) -> Result<(), RecordsError> {
        let mut names = BTreeSet::new();
        for record in self.structure.iter().chain(self.library) {
            if !names.insert(record.name) {
                return Err(RecordsError::DuplicateComponent(record.name));
            }
        }
        Ok(())
    }
}

/// The prop names with which a component declares the alt text of its element.
pub(crate) const ALT_TEXT_PROPS: &[&str] = &["descr", "alt", "altText"];

/// The components any parent takes: they do not decide the kind of a type's children.
pub const ANY_PARENT: &[&str] = &["Preserved", "AlternateContent"];

/// The components the deck builder lifts out of a shape tree into a graphic frame, which a
/// shape tree takes beside its schema children.
const SHAPE_TREE_EXTRA: &[&str] = &["Chart", "ExtendedChart", "SmartArt", "Diagram", "OleObject"];

/// The complex type of a shape tree.
const SHAPE_TREE: &str = "p:CT_GroupShape";

impl Registry {
    /// Every hand-written record of the product: its structure, preserved and library
    /// components.
    fn records(&self) -> impl Iterator<Item = &'static Record> {
        PRESENTATION_RECORDS
            .structure
            .iter()
            .chain(PRESENTATION_RECORDS.library)
    }

    /// The metadata record of a component.
    pub fn meta(&self, name: &str) -> Option<ComponentMeta> {
        if let Some(r) = self.records().find(|r| r.name == name) {
            return Some(r.meta());
        }
        let ct = self.ct_of(name)?;
        let ty = self.type_of(ct)?;
        Some(primitives::meta(self, &ty))
    }

    /// Every component's record, sorted by name.
    pub fn metas(&self) -> Vec<ComponentMeta> {
        let names = self.component_names();
        let mut out: Vec<ComponentMeta> = names.iter().filter_map(|n| self.meta(n)).collect();
        out.extend(
            self.records()
                .filter(|r| !names.iter().any(|n| n == r.name))
                .map(Record::meta),
        );
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// Whether an author can give the element `name` writes alt text: the component declares
    /// a prop for it (`descr`, `alt` or `altText`), or takes the schema props of a shape-tree
    /// element, whose non-visual properties hold `descr`.
    pub fn takes_alt_text(&self, name: &str) -> bool {
        let declares = |props: &[PropMeta]| props.iter().any(|p| ALT_TEXT_PROPS.contains(&p.name));
        let schema = |ct: &str| {
            self.type_of(ct).is_some_and(|t| {
                self.product()
                    .non_visual
                    .containers
                    .iter()
                    .any(|q| t.declares_qname(q))
            })
        };
        match self.meta(name).map(|m| m.props) {
            Some(PropSource::Declared(props)) => declares(props),
            Some(PropSource::DeclaredOver { over, declared, .. }) => {
                declares(declared) || schema(over)
            }
            Some(PropSource::Schema(ct)) => schema(ct),
            None => false,
        }
    }

    /// The child rule of a component.
    pub fn children_of(&self, name: &str) -> Option<ChildRule> {
        self.meta(name).map(|m| m.children)
    }

    /// The components and text a component takes as children, with every rule resolved:
    /// a schema rule to what the element writer takes, slots to what they accept, and a
    /// library component wherever the component it expands to is taken.
    pub fn accepted(&self, name: &str) -> Option<Accepted> {
        let meta = self.meta(name)?;
        let mut out = match meta.children {
            ChildRule::Schema(ct) => self.schema_children(ct),
            ChildRule::Slots(slots) => {
                let mut out = Accepted::default();
                for slot in slots {
                    for a in slot.accept {
                        self.accept_into(a, &mut out);
                    }
                }
                out
            }
            ChildRule::Text => Accepted {
                components: BTreeSet::new(),
                text: true,
            },
            ChildRule::None => Accepted::default(),
        };
        self.with_library(&mut out.components);
        // A slide pattern is called in a slide and nowhere else.
        if name == "Slide" {
            out.components.extend(
                self.contracts()
                    .filter(|c| c.level == Level::Slide)
                    .map(|c| c.id.to_string()),
            );
        }
        Some(out)
    }

    fn accept_into(&self, accept: &Accept, out: &mut Accepted) {
        match accept {
            Accept::Component(c) => {
                out.components.insert((*c).to_string());
            }
            Accept::Fields(ct) => {
                let fields = self.field_components(ct);
                out.components.extend(fields);
                // The element writer that fills the fields takes these beside them.
                out.components
                    .extend(ANY_PARENT.iter().map(|c| (*c).to_string()));
            }
            Accept::ShapeTree => {
                out.components
                    .extend(self.schema_children(SHAPE_TREE).components);
                out.components.insert(BOX.into());
            }
            Accept::UnlaidShapeTree => out
                .components
                .extend(self.schema_children(SHAPE_TREE).components),
            Accept::LaidOut => {
                out.components.extend(
                    self.schema_children(SHAPE_TREE)
                        .components
                        .into_iter()
                        .filter(|c| boxes::element_kind(self, c).is_some()),
                );
                out.components.insert(BOX.into());
            }
            Accept::Effects => out.components.extend(
                PRESENTATION_RECORDS
                    .library
                    .iter()
                    .filter(|r| r.category == Category::Animation && r.expands_to.is_none())
                    .map(|r| r.name.to_string()),
            ),
            Accept::Text => out.text = true,
            // What it holds is checked against the parent it stands in once the selection
            // resolves it.
            Accept::Parent => out.text = true,
        }
    }

    /// What the element writer takes in a complex type: its schema rule
    /// ([`Registry::schema_accepted`]), and in a shape tree the components the deck builder
    /// lifts into a graphic frame.
    fn schema_children(&self, ct: &str) -> Accepted {
        let mut out = self.schema_accepted(ct);
        if ct == SHAPE_TREE {
            out.components
                .extend(SHAPE_TREE_EXTRA.iter().map(|s| (*s).to_string()));
        }
        out
    }

    /// Adds every library component whose expansion is already taken.
    fn with_library(&self, components: &mut BTreeSet<String>) {
        let library: Vec<String> = PRESENTATION_RECORDS
            .library
            .iter()
            .filter(|r| r.expands_to.is_some_and(|t| components.contains(t)))
            .map(|r| r.name.to_string())
            .collect();
        components.extend(library);
    }

    /// The slot of a structure component a child goes to, in slot order; `None` when no
    /// slot takes it. Library components never reach the builder's slots: it expands them
    /// before it reads the tree.
    pub(crate) fn slot_for(&self, parent: &str, child: &Child) -> Option<&'static Slot> {
        let ChildRule::Slots(slots) = self.children_of(parent)? else {
            return None;
        };
        slots.iter().find(|slot| {
            slot.accept.iter().any(|a| match (a, child) {
                (Accept::Text, Child::Text(_)) => true,
                (Accept::Component(c), Child::Node(n)) => n.component == *c,
                (Accept::Fields(ct), Child::Node(n)) => {
                    self.field_components(ct).contains(&n.component)
                }
                (Accept::ShapeTree | Accept::UnlaidShapeTree | Accept::LaidOut, Child::Node(n)) => {
                    let mut taken = Accepted::default();
                    self.accept_into(a, &mut taken);
                    taken.components.contains(&n.component)
                }
                (Accept::Effects, Child::Node(n)) => PRESENTATION_RECORDS
                    .library
                    .iter()
                    .any(|r| r.name == n.component && r.category == Category::Animation),
                _ => false,
            })
        })
    }
}

impl ProductQueries for Registry {
    fn accepted(&self, name: &str) -> Option<Accepted> {
        Registry::accepted(self, name)
    }

    fn is_authoring(&self, name: &str) -> bool {
        self.meta(name).is_some_and(|m| m.tier == Tier::Authoring)
    }
}

#[cfg(test)]
mod tests;
