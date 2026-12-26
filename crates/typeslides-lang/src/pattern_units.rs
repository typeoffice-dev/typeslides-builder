//! A slide written without a pattern, read as content units and matched against the slide
//! patterns (`docs/design/deck-inputs.md`, 「패턴 적용」; `docs/design/component-model.md`,
//! 「역할 어휘」): `slide_content_units` names each unit with its role kind and standard role
//! name, and `pattern_candidates` gives the patterns and designs whose roles take them, each
//! with the mapping [`pattern_fill`](crate::pattern_fill) writes it from.
//!
//! One slide is read and the deck's context is the caller's, so a query costs the slide it
//! names and the patterns of the registry.

use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_registry::{Child, Node, Prop};
use typeslides_registry::Registry;
use typeslides_registry::contract::{DeckComponents, RoleKind};
use typeslides_registry::plan::PatternIntent;

use crate::ast::SLIDES_LANG;
use crate::build_diff::key_of;
use crate::describe::{DeckContext, LayoutInfo};
use crate::pattern_fill::{UnitChoice, UnitTo};
use crate::pattern_fit::{Placement, place, slot_on};
use crate::pattern_roles::RolePlaceholders;
use crate::pattern_sources::{PatternSources, PatternView, RoleView, roles_of};
use typecore_lang::QueryError;
use typecore_lang::ast::node_at;
use typecore_lang::value_source;

/// What a content unit is (`docs/design/component-model.md`, 「역할 어휘」, 내용 단위).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum UnitKind {
    Title,
    Subtitle,
    /// A paragraph, or an item of a list.
    TextItem,
    /// A figure: its value or its label.
    Figure,
    Chart,
    Table,
    Picture,
    /// A quote or its source.
    Quote,
}

/// One content unit of a slide.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ContentUnit {
    pub kind: UnitKind,
    /// The kind of role that takes it.
    pub role_kind: RoleKind,
    /// The standard role name it fills (`title`, `items`, `value`).
    pub role: String,
    /// The element, by its element path, and the value in it (its text when empty), as a
    /// [`UnitChoice`] names it.
    pub element: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<String>,
    /// The provenance key of the literal it was written as.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Its text: the characters a role's capacity counts.
    pub text: String,
}

/// The text of `node`'s text children, then of its element children, in order.
fn text_of(node: &Node) -> String {
    node.children
        .iter()
        .map(|c| match c {
            Child::Text(t) => t.clone(),
            Child::Node(n) => text_of(n),
        })
        .collect()
}

/// The first text child at or under `node`: the node that holds it and its index.
fn first_text(node: &Node) -> Option<(&Node, usize)> {
    node.children.iter().enumerate().find_map(|(i, c)| match c {
        Child::Text(t) if !t.trim().is_empty() => Some((node, i)),
        Child::Text(_) => None,
        Child::Node(n) => first_text(n),
    })
}

/// The placeholder type a node fills, where it is a placeholder.
fn placeholder_type(node: &Node) -> Option<String> {
    match node.component.as_str() {
        "Title" => Some("title".into()),
        "CenteredTitle" => Some("ctrTitle".into()),
        "Subtitle" => Some("subTitle".into()),
        "Placeholder" => match node.props.get("type") {
            Some(Prop::String(t)) => Some(t.clone()),
            _ => Some("obj".into()),
        },
        _ => None,
    }
}

/// The standard role names a content unit can fill, with its kind.
const STANDARD: &[(&str, UnitKind)] = &[
    ("title", UnitKind::Title),
    ("subtitle", UnitKind::Subtitle),
    ("body", UnitKind::TextItem),
    ("description", UnitKind::TextItem),
    ("summary", UnitKind::TextItem),
    ("center", UnitKind::TextItem),
    ("value", UnitKind::Figure),
    ("label", UnitKind::Figure),
    ("delta", UnitKind::Figure),
    ("quote", UnitKind::Quote),
    ("source", UnitKind::Quote),
];

struct Reader<'a> {
    files: &'a Files,
    tree: &'a Node,
    registry: &'a Registry,
    /// The deck's own components: a call of one is read through its contract.
    deck: Arc<DeckComponents>,
    out: Vec<ContentUnit>,
}

impl Reader<'_> {
    /// The provenance key of the literal the value at `path` of the node at `element` (its
    /// first text where `path` is empty) was written as.
    fn key(&self, node: &Node, path: &[String]) -> Option<String> {
        let (element, path) = if path.is_empty() {
            let (holder, i) = first_text(node)?;
            (
                holder.path.to_string(),
                vec!["children".into(), i.to_string()],
            )
        } else {
            (node.path.to_string(), path.to_vec())
        };
        let source = value_source(&SLIDES_LANG, self.files, self.tree, &element, &path).ok()?;
        key_of(self.files, &source.written?)
    }

    fn push(
        &mut self,
        kind: UnitKind,
        role_kind: RoleKind,
        role: &str,
        node: &Node,
        path: Vec<String>,
        text: String,
    ) {
        let key = self.key(node, &path);
        self.out.push(ContentUnit {
            kind,
            role_kind,
            role: role.to_string(),
            element: node.path.to_string(),
            path,
            key,
            text,
        });
    }

    /// The units of a node of the slide and the nodes under it.
    fn read(&mut self, node: &Node) {
        if let Some(ty) = placeholder_type(node) {
            match ty.as_str() {
                "title" | "ctrTitle" => {
                    let t = text_of(node).trim().to_string();
                    self.push(
                        UnitKind::Title,
                        RoleKind::Text,
                        "title",
                        node,
                        Vec::new(),
                        t,
                    );
                    return;
                }
                "subTitle" => {
                    let t = text_of(node).trim().to_string();
                    self.push(
                        UnitKind::Subtitle,
                        RoleKind::Text,
                        "subtitle",
                        node,
                        Vec::new(),
                        t,
                    );
                    return;
                }
                _ => {}
            }
        }
        match node.component.as_str() {
            "P" => {
                let t = text_of(node).trim().to_string();
                if !t.is_empty() {
                    self.push(
                        UnitKind::TextItem,
                        RoleKind::Text,
                        "items",
                        node,
                        Vec::new(),
                        t,
                    );
                }
                return;
            }
            "Picture" => {
                let t = match node.props.get("descr") {
                    Some(Prop::String(d)) => d.clone(),
                    _ => String::new(),
                };
                self.push(
                    UnitKind::Picture,
                    RoleKind::Picture,
                    "picture",
                    node,
                    Vec::new(),
                    t,
                );
                return;
            }
            "Chart" => {
                self.push(
                    UnitKind::Chart,
                    RoleKind::Chart,
                    "chart",
                    node,
                    Vec::new(),
                    String::new(),
                );
                return;
            }
            _ => {}
        }
        if let Some(contract) = self.deck.contract_of(self.registry, &node.component) {
            self.call(node, &roles_of(contract));
            return;
        }
        for c in &node.children {
            if let Child::Node(n) = c {
                self.read(n);
            }
        }
    }

    /// The units of a library call: its list items, its chart and table, and the values of its
    /// roles of a standard name.
    fn call(&mut self, node: &Node, roles: &[RoleView]) {
        for role in roles {
            match role.kind {
                RoleKind::Chart => {
                    self.push(
                        UnitKind::Chart,
                        RoleKind::Chart,
                        "chart",
                        node,
                        Vec::new(),
                        String::new(),
                    );
                    return;
                }
                RoleKind::Table => {
                    self.push(
                        UnitKind::Table,
                        RoleKind::Table,
                        "table",
                        node,
                        Vec::new(),
                        String::new(),
                    );
                    return;
                }
                _ => {}
            }
        }
        for role in roles {
            match (role.kind, node.props.get(&role.name)) {
                (RoleKind::List, Some(Prop::List(items))) if role.name == "items" => {
                    for (i, item) in items.iter().enumerate() {
                        let text = match item {
                            Prop::String(s) => s.clone(),
                            Prop::Object(o) => match o.get("text") {
                                Some(Prop::String(s)) => s.clone(),
                                _ => continue,
                            },
                            _ => continue,
                        };
                        let path = match item {
                            Prop::Object(_) => vec!["items".into(), i.to_string(), "text".into()],
                            _ => vec!["items".into(), i.to_string()],
                        };
                        self.push(
                            UnitKind::TextItem,
                            RoleKind::Text,
                            "items",
                            node,
                            path,
                            text,
                        );
                    }
                }
                (RoleKind::Text, Some(Prop::String(text))) => {
                    if let Some((name, kind)) = STANDARD.iter().find(|(n, _)| *n == role.name) {
                        self.push(
                            *kind,
                            RoleKind::Text,
                            name,
                            node,
                            vec![role.name.clone()],
                            text.clone(),
                        );
                    }
                }
                (RoleKind::Picture, Some(Prop::String(file))) => {
                    self.push(
                        UnitKind::Picture,
                        RoleKind::Picture,
                        "picture",
                        node,
                        vec![role.name.clone()],
                        file.clone(),
                    );
                }
                _ => {}
            }
        }
    }
}

/// The content units of the slide at `slide` (its element path) of the deck `tree` evaluated
/// to, from `files`: its title and subtitle, each paragraph and list item, each figure's
/// value and label, its charts, tables and pictures, each quote and source, in the slide's
/// order. Its speaker notes are no content of it.
pub fn slide_content_units(
    files: &Files,
    tree: &Node,
    slide: &str,
) -> Result<Vec<ContentUnit>, QueryError> {
    let node = node_at(tree, slide).ok_or_else(|| QueryError::NoElement {
        element: slide.to_string(),
    })?;
    if node.component != "Slide" {
        return Err(QueryError::edit(format!("{slide} is no <Slide>")));
    }
    let mut reader = Reader {
        files,
        tree,
        registry: Registry::shared(),
        deck: DeckComponents::of_files(Registry::shared(), files),
        out: Vec::new(),
    };
    for c in &node.children {
        if let Child::Node(n) = c
            && n.component != "Notes"
        {
            reader.read(n);
        }
    }
    Ok(reader.out)
}

/// A required role of a slide pattern that none of a slide's content units fills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct UnfilledRole {
    pub role: String,
    pub kind: RoleKind,
}

/// A slide pattern and design that takes a slide's content units.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PatternCandidate {
    pub pattern: String,
    pub design: String,
    /// The deck's slide layout the design is placed on; none where no layout holds every
    /// placeholder it fills.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    /// How many units the roles take within their capacity on the deck.
    pub moved: usize,
    /// How many units the slide has.
    pub units: usize,
    /// The units a role would take but its capacity on the deck does not hold, by element.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overflowing: Vec<String>,
    /// The required roles no unit fills, which [`pattern_fill`](crate::pattern_fill) writes the
    /// pattern's sample in. A pattern with any is one of [`patterns_by_name`] alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unfilled: Vec<UnfilledRole>,
    /// Whether one of the pattern's intents is the slide's planned intent.
    pub intended: bool,
    /// The mapping [`pattern_fill`](crate::pattern_fill) writes the call from: each unit a
    /// role takes, the others left where they are.
    pub mapping: Vec<UnitChoice>,
}

/// Whether a role takes a unit: by the unit's standard name, or by kind for a list, a chart,
/// a table, a picture and a component.
fn takes(role: &RoleView, unit: &ContentUnit) -> bool {
    match role.kind {
        RoleKind::List => {
            unit.kind == UnitKind::TextItem
                && role.items.len() == 1
                && role.items[0].name.is_empty()
                && role.items[0].kind == RoleKind::Text
        }
        RoleKind::Chart => unit.kind == UnitKind::Chart,
        RoleKind::Table => unit.kind == UnitKind::Table,
        RoleKind::Picture => unit.kind == UnitKind::Picture,
        RoleKind::Component => {
            matches!(
                unit.kind,
                UnitKind::Chart | UnitKind::Table | UnitKind::Picture
            ) && unit.path.is_empty()
        }
        RoleKind::Text => unit.role == role.name,
        _ => false,
    }
}

/// What becomes of a slide's units in a pattern, as [`PatternCandidate`] tells it.
struct Mapped {
    mapping: Vec<UnitChoice>,
    moved: usize,
    overflowing: Vec<String>,
    unfilled: Vec<UnfilledRole>,
}

/// The mapping of `units` to the roles of `contract`: each role, in its order, takes the
/// units it takes that no role before it took, as many as its room holds; a unit past its room
/// overflows.
fn mapping(
    contract: &PatternView,
    units: &[ContentUnit],
    layout: Option<&LayoutInfo>,
    pairs: &RolePlaceholders,
) -> Mapped {
    let mut taken = vec![false; units.len()];
    let mut out = Vec::new();
    let mut moved = 0;
    let mut overflowing = Vec::new();
    let mut unfilled = Vec::new();
    for role in &contract.roles {
        // What the role takes on the deck, as `search_patterns_in` tells it.
        let room = slot_on(layout, role, pairs);
        let mut held = 0u32;
        for (i, unit) in units.iter().enumerate() {
            if taken[i] || !takes(role, unit) {
                continue;
            }
            if held >= room.items {
                if role.kind == RoleKind::List {
                    taken[i] = true;
                    overflowing.push(unit.element.clone());
                }
                continue;
            }
            taken[i] = true;
            let chars = unit.text.chars().count() as u32;
            if room.chars.is_some_and(|c| chars > c) {
                overflowing.push(unit.element.clone());
                continue;
            }
            held += 1;
            moved += 1;
            out.push(UnitChoice {
                element: unit.element.clone(),
                path: unit.path.clone(),
                to: UnitTo::Role {
                    role: role.name.to_string(),
                },
            });
            if role.kind != RoleKind::List {
                break;
            }
        }
        let filled = out
            .iter()
            .any(|u| matches!(&u.to, UnitTo::Role { role: r } if *r == role.name));
        if role.required && !filled {
            unfilled.push(UnfilledRole {
                role: role.name.clone(),
                kind: role.kind,
            });
        }
    }
    Mapped {
        mapping: out,
        moved,
        overflowing,
        unfilled,
    }
}

/// The slide patterns and designs that take the content units of the slide at `slide` (its
/// element path), best first: by how many units they take within their capacity re-placed on
/// the deck (`context`, [`describe_deck`](crate::describe_deck)), then those whose intents hold
/// the slide's planned intent, then those placed on a layout of the deck. A pattern a required
/// role of which no unit fills is left out.
pub fn pattern_candidates(
    registry: &Registry,
    files: &Files,
    built: &Built,
    tree: &Node,
    context: &DeckContext,
    slide: &str,
) -> Result<Vec<PatternCandidate>, QueryError> {
    let mut found = patterns_by_name(registry, files, built, tree, context, slide)?;
    found.retain(|candidate| candidate.unfilled.is_empty());
    Ok(found)
}

/// Every slide pattern and design of the library and of the deck, for one a person chooses by
/// name: what becomes of the content units of the slide at `slide` in each, in the order of
/// [`pattern_candidates`], those with a required role no unit fills after all others.
pub fn patterns_by_name(
    registry: &Registry,
    files: &Files,
    built: &Built,
    tree: &Node,
    context: &DeckContext,
    slide: &str,
) -> Result<Vec<PatternCandidate>, QueryError> {
    let sources = PatternSources::of_deck(registry, files);
    let mut patterns = Vec::new();
    for view in sources.views() {
        let mut designs = Vec::new();
        for id in &view.designs {
            let layout_type = sources.layout_type(&view, id)?;
            designs.push((id.clone(), layout_type));
        }
        patterns.push((view, designs));
    }
    placings_of(&sources, &patterns, files, built, tree, context, slide)
}

/// A slide pattern with its designs, each with the slide layout type it is placed by.
pub(crate) type PatternDesigns = Vec<(PatternView, Vec<(String, Option<String>)>)>;

/// [`patterns_by_name`] over the slide patterns `patterns`, each with its designs.
fn placings_of(
    sources: &PatternSources<'_>,
    patterns: &PatternDesigns,
    files: &Files,
    built: &Built,
    tree: &Node,
    context: &DeckContext,
    slide: &str,
) -> Result<Vec<PatternCandidate>, QueryError> {
    let units = slide_content_units(files, tree, slide)?;
    let key = node_at(tree, slide).and_then(|n| n.key.clone());
    let intent: Option<PatternIntent> = context.plan.as_ref().and_then(|p| {
        let plan = p.plan.as_ref()?;
        plan.slides
            .iter()
            .find(|s| Some(&s.key) == key.as_ref())?
            .intent
    });
    let layouts: Vec<&LayoutInfo> = context.masters.iter().flat_map(|m| &m.layouts).collect();
    let mut out = Vec::new();
    for (contract, designs) in patterns {
        for (design, layout_type) in designs {
            // Where `pattern_fill` places the call.
            let placed = place(built, contract, layout_type.as_deref());
            let layout = (placed.placement == Placement::Placed)
                .then_some(placed.layout)
                .flatten();
            let on = layout
                .as_deref()
                .and_then(|id| layouts.iter().copied().find(|l| l.id == id));
            let pairs = sources.pairing(contract, design);
            let Mapped {
                mapping,
                moved,
                overflowing,
                unfilled,
            } = mapping(contract, &units, on, &pairs);
            out.push(PatternCandidate {
                pattern: contract.id.clone(),
                design: design.clone(),
                layout,
                moved,
                units: units.len(),
                overflowing,
                unfilled,
                intended: intent.is_some_and(|i| contract.intents.contains(&i)),
                mapping,
            });
        }
    }
    out.sort_by(|a, b| {
        a.unfilled
            .is_empty()
            .cmp(&b.unfilled.is_empty())
            .reverse()
            .then(b.moved.cmp(&a.moved))
            .then(b.intended.cmp(&a.intended))
            .then(b.layout.is_some().cmp(&a.layout.is_some()))
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::str;
    use typeslides_doc::PLAN;

    use typeslides_doc::{ENTRY, build, evaluate, read_folder};
    use typeslides_registry::contract::{
        ComponentContract, DesignForm, DesignMeta, Gallery, InsertMeta, Level, Placeholders,
        RoleMeta,
    };
    use typeslides_registry::meta::{PropGroup, PropMeta, TsType};

    use super::*;
    use crate::ast::SLIDES_LANG;
    use crate::describe_deck;
    use crate::pattern_fill::{DesignRef, fill_with};
    use typecore_lang::ast::lower;
    use typecore_lang::ast::support::apply;

    const fn role(name: &'static str, kind: RoleKind, required: bool) -> RoleMeta {
        RoleMeta {
            name,
            kind,
            required,
            children: false,
            items: &[],
            min: None,
            max: None,
            levels: None,
            accepts: &[],
            chars: None,
            prop: PropMeta::new(name, TsType::Name("string"), PropGroup::Required, ""),
        }
    }

    const ITEM: RoleMeta = role("", RoleKind::Text, true);

    const fn points(max: u32) -> RoleMeta {
        RoleMeta {
            items: &[ITEM],
            max: Some(max),
            ..role("points", RoleKind::List, true)
        }
    }

    /// A slide pattern of a title and up to three points.
    const POINTS: ComponentContract = ComponentContract {
        id: "PointsSlide",
        level: Level::Slide,
        version: 1,
        label: None,
        summary: "A title over a list of points.",
        gallery: Gallery::Text,
        also: None,
        relations: &[],
        intents: &[PatternIntent::ParallelSequence],
        keywords: &[],
        roles: &[role("title", RoleKind::Text, true), points(3)],
        settings: &[],
        insert: InsertMeta::NONE,
        placeholders: Some(Placeholders {
            fills: &["title"],
            area: Some(("body", 1)),
        }),
        default_design: "basic",
        mappings: &[],
        changes: None,
    };

    /// The same, with room for two points.
    const PAIR: ComponentContract = ComponentContract {
        id: "PairSlide",
        intents: &[],
        roles: &[role("title", RoleKind::Text, true), points(2)],
        ..POINTS
    };

    /// A quote and its source, which the slide has neither of.
    const QUOTE: ComponentContract = ComponentContract {
        id: "QuoteSlide",
        roles: &[
            role("quote", RoleKind::Text, true),
            role("source", RoleKind::Text, false),
        ],
        ..POINTS
    };

    const fn design(component: &'static str) -> DesignMeta {
        DesignMeta {
            component,
            id: "basic",
            version: 1,
            label: None,
            form: DesignForm::Tree {
                module: "@typeslides/library/patterns/PointsSlide/designs/basic.tsx",
            },
            requires_contract: 1,
            renders: &[],
            limits: &[],
            settings: &[],
            layout_type: Some("obj"),
            changes: None,
        }
    }

    const POINTS_BASIC: DesignMeta = design("PointsSlide");
    const PAIR_BASIC: DesignMeta = design("PairSlide");
    const QUOTE_BASIC: DesignMeta = design("QuoteSlide");

    /// The example master's deck with a two-content slide of three points, and a plan that
    /// names its intent.
    fn deck() -> Files {
        let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/components");
        let mut files: Files = read_folder(&package.join("catalog/examples/_shared"))
            .expect("the master")
            .into_iter()
            .map(|(path, bytes)| (format!("_shared/{path}"), bytes))
            .collect();
        files.insert(
            ENTRY.into(),
            b"import { P, Placeholder, Presentation, Slide, Title } from \"@typeslides/components\";\nimport { ExampleMaster } from \"./_shared/master\";\n\nexport default (\n  <Presentation slideSize={{ width: \"33.867cm\", height: \"19.05cm\" }}>\n    <ExampleMaster />\n    <Slide layout=\"twoObj\" key=\"two\">\n      <Title>Results</Title>\n      <Placeholder key=\"left\" type=\"body\" idx={1}><P>Revenue grew</P><P>Costs fell</P></Placeholder>\n      <Placeholder key=\"right\" type=\"body\" idx={2}><P>Margin held</P></Placeholder>\n    </Slide>\n  </Presentation>\n);\n".to_vec(),
        );
        files.insert(
            PLAN.into(),
            br#"{ "audience": "a", "purpose": "p", "outcome": "o", "coreMessage": "c",
                  "delivery": "presented", "readingMode": "balanced",
                  "slides": [ { "key": "two", "title": "Results", "coreMessage": "c",
                                "intent": "parallel-sequence" } ] }"#
                .to_vec(),
        );
        files
    }

    const SLIDE: &str = "Presentation[0]/Slide[\"two\"]";

    #[test]
    fn a_slide_reads_as_its_title_and_its_paragraphs_in_order() {
        let files = deck();
        let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
        let units = slide_content_units(&files, &tree, SLIDE).expect("the units");
        let named: Vec<(UnitKind, &str, &str)> = units
            .iter()
            .map(|u| (u.kind, u.role.as_str(), u.text.as_str()))
            .collect();
        assert_eq!(
            named,
            [
                (UnitKind::Title, "title", "Results"),
                (UnitKind::TextItem, "items", "Revenue grew"),
                (UnitKind::TextItem, "items", "Costs fell"),
                (UnitKind::TextItem, "items", "Margin held"),
            ]
        );
        assert!(
            units.iter().all(|u| u.key.is_some()),
            "each unit names its literal: {units:#?}"
        );
    }

    #[test]
    fn the_candidates_are_ordered_by_the_units_they_take_and_the_planned_intent() {
        let files = deck();
        let built = build(&files, ENTRY, None).expect("the deck builds");
        let tree = evaluate(&files, ENTRY).expect("the deck evaluates").root;
        let context = describe_deck(&built, &tree, &files, None);
        let of = |contract: &ComponentContract, design: &DesignMeta| {
            (
                PatternView::of_contract(contract),
                vec![(
                    design.id.to_string(),
                    design.layout_type.map(str::to_string),
                )],
            )
        };
        let contracts = vec![
            of(&PAIR, &PAIR_BASIC),
            of(&QUOTE, &QUOTE_BASIC),
            of(&POINTS, &POINTS_BASIC),
        ];
        let found = placings_of(
            &PatternSources::library(),
            &contracts,
            &files,
            &built,
            &tree,
            &context,
            SLIDE,
        )
        .expect("the candidates");
        let order: Vec<(&str, usize, bool)> = found
            .iter()
            .map(|c| (c.pattern.as_str(), c.moved, c.intended))
            .collect();
        // The quote pattern takes no unit and leaves its quote unfilled, so it comes last though it
        // has the planned intent as the points have; the pair overflows by one.
        let expected = [
            ("PointsSlide", 4, true),
            ("PairSlide", 3, false),
            ("QuoteSlide", 0, true),
        ];
        assert_eq!(order, expected);
        assert!(!found[2].unfilled.is_empty(), "{:#?}", found[2]);
        assert_eq!(found[1].overflowing.len(), 1, "{:#?}", found[1]);
        assert_eq!(found[0].layout.as_deref(), Some("obj"));

        // The best candidate's mapping fills the pattern.
        let fill = fill_with(
            &files,
            &built,
            &tree,
            SLIDE,
            &PatternView::of_contract(&POINTS),
            DesignRef {
                sources: &PatternSources::library(),
                id: POINTS_BASIC.id,
                layout_type: POINTS_BASIC.layout_type,
                sample: None,
            },
            &found[0].mapping,
        )
        .expect("the fill");
        let edits = lower(&SLIDES_LANG, &files, Some(&tree), &fill.edits).expect("the edits lower");
        let text = apply(str::from_utf8(&files[ENTRY]).unwrap(), &edits);
        assert!(
            text.contains(
                "<PointsSlide design=\"basic\" title=\"Results\" points={[\"Revenue grew\", \"Costs fell\", \"Margin held\"]} />"
            ),
            "{text}"
        );
    }
}
