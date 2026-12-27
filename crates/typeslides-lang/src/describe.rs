//! `describe_deck` and `typeslides describe`: what an author needs to know about a deck before
//! writing into it, computed from the built deck and never from its TSX text
//! (`docs/design/agent-authoring.md`, deck context).

use std::collections::BTreeMap;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Serialize;
use typecore_author::Literal;
use typecore_author::edit::{VariableMeta, variable_uses, variables};
use typecore_color::SchemeColorKey;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::terms::{read_glossary, term_needs_dictionary};
use typecore_doc::variants::variant_settings;
use typecore_font::AppFonts;
use typecore_model::schema::a;
use typecore_ooxml::{Emu, Value};
use typecore_registry::glossary::GlossaryFile;
use typecore_registry::{ElementPath, Node};
use typeslides_doc::{
    Autofit, Axis, CONFIG, Convention, DataFile, DeckModel, Diagnostic, DictionaryState, Inventory,
    PLAN, PlaceholderMeasure, check_plan, conventions_of, deck_config, dictionary_state,
    placeholder_measures, scheme_uses, slide_nodes, slide_title,
};
use typeslides_doc::{GLOSSARY, PRESENTATION_VARIANTS};
use typeslides_model::deck::Deck;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_registry::layout::PartRef;
use typeslides_registry::plan::PlanFile;

use crate::ast::SLIDES_LANG;
use typecore_lang::ProductLang;
use typecore_lang::ast::ops::modules;
use typecore_lang::{AuthoringUnit, EmuRect, Rect, Size, authoring_unit};

/// A theme colour slot, its colour and how often the deck's slides name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ThemeColor {
    pub slot: String,
    /// `RRGGBB`; `None` where the theme's colour scheme could not be resolved.
    pub hex: Option<String>,
    /// How many times the deck's slides name the slot as a scheme colour.
    pub uses: usize,
}

/// A theme font of one script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ThemeFont {
    /// `latin`, `eastAsian` or `complex`.
    pub script: String,
    /// The typeface the theme names.
    pub typeface: String,
    /// The face text in the typeface was measured in, where the layout measured it in
    /// another; `None` where it was measured in its own face, or by estimate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured_in: Option<String>,
}

/// One master's theme: its colours and its heading and body fonts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Theme {
    pub colors: Vec<ThemeColor>,
    pub heading_fonts: Vec<ThemeFont>,
    pub body_fonts: Vec<ThemeFont>,
}

/// What one script's reference text takes in a placeholder at its default size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CapacityInfo {
    /// `latin` or `hangul`: the pangram measured (`The quick brown fox jumps over the lazy
    /// dog.`, `다람쥐 헌 쳇바퀴에 타고파.`), repeated.
    pub script: String,
    /// The lines that end within the box.
    pub lines: usize,
    /// The characters of a full line, spaces included.
    pub chars_per_line: usize,
}

/// A placeholder of a master or a slide layout.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PlaceholderInfo {
    /// Its `type` (`title`, `body`, ...); `obj` where it states none.
    #[serde(rename = "type")]
    pub kind: String,
    pub idx: Option<i64>,
    pub name: Option<String>,
    /// Its box: its own, else the one it inherits from its master.
    pub frame: Option<Rect>,
    /// The size its first-level text takes, in points; `None` for a placeholder that is
    /// not a shape.
    pub default_size: Option<f64>,
    /// `none`, `shrink` (`normAutofit`) or `resize` (`spAutoFit`).
    pub autofit: Option<String>,
    /// One per script of the deck: Latin always, Hangul where a slide holds Hangul.
    pub capacity: Vec<CapacityInfo>,
}

/// A slide layout.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct LayoutInfo {
    /// The id a slide names it by.
    pub id: String,
    pub name: Option<String>,
    /// Its `type` (`title`, `obj`, `twoObj`, ...).
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub placeholders: Vec<PlaceholderInfo>,
}

/// A master, its theme and its slide layouts.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct MasterInfo {
    pub id: String,
    pub name: Option<String>,
    pub theme: Theme,
    pub placeholders: Vec<PlaceholderInfo>,
    pub layouts: Vec<LayoutInfo>,
}

/// A placeholder a slide fills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FilledPlaceholder {
    #[serde(rename = "type")]
    pub kind: String,
    pub idx: Option<i64>,
}

/// A slide.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct SlideInfo {
    pub key: String,
    /// The id of its slide layout.
    pub layout: String,
    /// The text of its title placeholder.
    pub title: Option<String>,
    pub placeholders: Vec<FilledPlaceholder>,
    /// How many diagnostics of the build are about an element of the slide.
    pub diagnostics: usize,
}

/// The value most slides holding one placeholder of one layout give one of its properties:
/// the deck's style to follow (`style-divergent` reports the other slides against it).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ConventionInfo {
    /// The slide layout's id.
    pub layout: String,
    /// The placeholder's `type` and `idx`.
    #[serde(rename = "type")]
    pub kind: String,
    pub idx: Option<i64>,
    /// `frame`, `size` (the first visible run's drawn size) or `color` (its glyph color).
    pub property: String,
    /// For `color`, the text color the backgrounds of the slides it was counted among read
    /// with: `dark`, `light` or `other`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// The size (`24pt`) or the color (`1F2937`); `None` for a frame.
    pub value: Option<String>,
    /// The frame, for the property `frame`.
    pub frame: Option<Rect>,
    /// How many of the slides give it the value, and how many hold the placeholder.
    pub count: usize,
    pub of: usize,
}

/// The plan file and what holding it against the deck found.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PlanContext {
    /// The plan, when it reads under `catalog/plan.schema.json`.
    pub plan: Option<PlanFile>,
    /// `plan-invalid`, or the comparison's `plan-slide-missing`, `plan-slide-unplanned` and
    /// `plan-title-mismatch`.
    pub diagnostics: Vec<Diagnostic>,
}

/// A deck's context.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct DeckContext {
    /// The unit the deck's lengths are written in, and every length here is given in.
    pub unit: AuthoringUnit,
    pub slide_size: Option<Size>,
    pub masters: Vec<MasterInfo>,
    pub slides: Vec<SlideInfo>,
    pub conventions: Vec<ConventionInfo>,
    /// The deck policy as the deck config states it (`policy` of
    /// `.typeslides/config.json`); `None` for a deck without one or a config that does not
    /// read.
    pub policy: Option<serde_json::Value>,
    /// `None` for a deck without a plan file.
    pub plan: Option<PlanContext>,
    /// The deck glossary, whole, so an author knows the terms before writing; `None` for a
    /// deck without one or a glossary that does not read (`glossary-invalid`).
    pub glossary: Option<GlossaryFile>,
    /// Whether a glossary term in Han or kana waits for the word dictionary, so the glossary's
    /// findings are not complete yet.
    pub glossary_pending: bool,
    /// The document variables of the module the deck config's `variables` names, in the
    /// order it declares them; empty for a deck without one.
    pub variables: Vec<VariableInfo>,
    /// The document variants' axes that have options, with them; empty for a deck without
    /// any or whose settings do not read (`typeslides variants` says why).
    pub variants: Vec<VariantAxis>,
    /// The data files the deck reads, each with its format, status and sheets
    /// (`docs/design/deck-inputs.md`, 「데이터 원본」).
    pub data: Vec<DataFile>,
}

/// One document variant axis and its options (`docs/design/deck-inputs.md`, 「문서 변형」).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct VariantAxis {
    pub axis: Axis,
    pub options: Vec<VariantOption>,
}

/// One option of a variant axis.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct VariantOption {
    pub id: String,
    pub label: String,
}

/// The deck's variant axes with options.
fn variants_of(files: &Files) -> Vec<VariantAxis> {
    let Ok(config) = deck_config(files) else {
        return Vec::new();
    };
    let Ok(settings) = variant_settings(files, &PRESENTATION_VARIANTS, config.variants.as_ref())
    else {
        return Vec::new();
    };
    let settings = settings.choices();
    Axis::ALL
        .into_iter()
        .filter_map(|axis| {
            let options: Vec<VariantOption> = settings
                .options(axis)
                .into_iter()
                .map(|(id, label)| VariantOption {
                    id: id.to_string(),
                    label: label.to_string(),
                })
                .collect();
            (!options.is_empty()).then_some(VariantAxis { axis, options })
        })
        .collect()
}

/// One document variable (`docs/design/agent-authoring.md`, 「문서 변수」).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct VariableInfo {
    /// Its code name, the `const` the variables module exports.
    pub name: String,
    /// What its `@variable` comment states: the display name, the kind, and a date's format
    /// and date; none where the comment is missing or does not read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<VariableMeta>,
    /// Its value as written: a string or a number.
    pub value: serde_json::Value,
    /// How many places of the deck read it.
    pub uses: usize,
}

/// The deck's document variables, with how many places read each.
fn variables_of(files: &Files) -> Vec<VariableInfo> {
    let Some(module) = SLIDES_LANG.config(files).ok().and_then(|c| c.variables) else {
        return Vec::new();
    };
    let Some(text) = files.get(&module).and_then(|b| std::str::from_utf8(b).ok()) else {
        return Vec::new();
    };
    let Ok(found) = variables(&module, text) else {
        return Vec::new();
    };
    let uses = variable_uses(&modules(files), &module);
    found
        .into_iter()
        .map(|v| VariableInfo {
            uses: uses.get(&v.name).copied().unwrap_or(0),
            value: match v.value {
                Literal::String(s) => serde_json::Value::String(s),
                Literal::Number(n) => serde_json::json!(n),
                Literal::Bool(b) => serde_json::Value::Bool(b),
                Literal::Null => serde_json::Value::Null,
            },
            meta: v.meta,
            name: v.name,
        })
        .collect()
}

fn emu(value: Option<Emu>) -> i64 {
    value.map_or(0, |e| e.0)
}

pub(crate) fn frame_of(xfrm: &a::Transform2D, unit: AuthoringUnit) -> Rect {
    let (x, y) = xfrm.off.as_deref().map_or((0, 0), |o| (emu(o.x), emu(o.y)));
    let (cx, cy) = xfrm
        .ext
        .as_deref()
        .map_or((0, 0), |e| (emu(e.cx), emu(e.cy)));
    Rect::new(EmuRect { x, y, cx, cy }, unit)
}

/// The shape-tree nodes of a part that can be placeholders, at the top of its tree, each
/// with its index among the tree's children.
pub(crate) fn placed(tree: Option<&p::GroupShape>) -> Vec<(usize, Placed<'_>)> {
    tree.map(|t| {
        t.choice
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match c {
                p::GroupShapeChoiceChoice::Sp(s) => Some((i, Placed::Shape(s))),
                p::GroupShapeChoiceChoice::Pic(s) => Some((i, Placed::Picture(s))),
                p::GroupShapeChoiceChoice::GraphicFrame(s) => Some((i, Placed::Frame(s))),
                p::GroupShapeChoiceChoice::CxnSp(s) => Some((i, Placed::Connector(s))),
                _ => None,
            })
            .collect()
    })
    .unwrap_or_default()
}

pub(crate) fn placeholder_type(ph: &p::Placeholder) -> String {
    ph.type_
        .as_ref()
        .map_or_else(|| "obj".to_string(), |t| t.format())
}

fn name_of(node: Placed<'_>) -> Option<String> {
    let c_nv_pr = match node {
        Placed::Shape(s) => s.nv_sp_pr.as_deref()?.c_nv_pr.as_deref(),
        Placed::Picture(s) => s.nv_pic_pr.as_deref()?.c_nv_pr.as_deref(),
        Placed::Frame(s) => s.nv_graphic_frame_pr.as_deref()?.c_nv_pr.as_deref(),
        Placed::Connector(s) => s.nv_cxn_sp_pr.as_deref()?.c_nv_pr.as_deref(),
    };
    c_nv_pr
        .and_then(|c| c.name.clone())
        .filter(|n| !n.is_empty())
}

fn autofit(a: Autofit) -> &'static str {
    match a {
        Autofit::None => "none",
        Autofit::Shrink => "shrink",
        Autofit::Resize => "resize",
    }
}

/// The placeholders of a part's tree, each with its box as `scope` resolves it and its
/// measure from `measures`.
fn placeholders(
    tree: Option<&p::GroupShape>,
    scope: Option<&Scope<'_>>,
    part: PartRef,
    measures: &[PlaceholderMeasure],
    unit: AuthoringUnit,
) -> Vec<PlaceholderInfo> {
    placed(tree)
        .into_iter()
        .filter_map(|(index, node)| {
            let ph = node.placeholder()?;
            let frame = scope
                .and_then(|s| s.transform(node))
                .map(|applied| frame_of(applied.value, unit));
            let measure = measures.iter().find(|m| m.part == part && m.index == index);
            Some(PlaceholderInfo {
                kind: placeholder_type(ph),
                idx: ph.idx,
                name: name_of(node),
                frame,
                default_size: measure.map(|m| m.default_size),
                autofit: measure.map(|m| autofit(m.autofit).to_string()),
                capacity: measure
                    .map(|m| {
                        m.capacity
                            .iter()
                            .map(|c| CapacityInfo {
                                script: c.script.to_string(),
                                lines: c.lines,
                                chars_per_line: c.chars_per_line,
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .collect()
}

fn theme(deck: &Deck, index: usize, model: &DeckModel, uses: &BTreeMap<String, usize>) -> Theme {
    let scheme = Scope::master(deck, index)
        .ok()
        .and_then(|s| s.palette().ok())
        .and_then(|p| p.scheme);
    let colors = SchemeColorKey::ALL
        .iter()
        .map(|key| ThemeColor {
            slot: key.as_str().to_string(),
            hex: scheme.map(|s| {
                s.get(*key)
                    .to_hex_upper()
                    .trim_start_matches('#')
                    .to_string()
            }),
            uses: uses.get(key.as_str()).copied().unwrap_or(0),
        })
        .collect();
    let fonts = deck.masters[index]
        .theme
        .theme_elements
        .as_ref()
        .and_then(|t| t.font_scheme.as_deref());
    let measured_in = |typeface: &str| {
        model
            .layout
            .substitutions
            .iter()
            .find(|s| s.requested == typeface)
            .and_then(|s| s.used.clone())
    };
    let collection = |c: Option<&a::FontCollection>| -> Vec<ThemeFont> {
        let Some(c) = c else {
            return Vec::new();
        };
        [
            ("latin", &c.latin),
            ("eastAsian", &c.ea),
            ("complex", &c.cs),
        ]
        .into_iter()
        .filter_map(|(script, font)| {
            let typeface = font.as_deref()?.typeface.clone()?;
            (!typeface.is_empty()).then(|| ThemeFont {
                script: script.to_string(),
                measured_in: measured_in(&typeface),
                typeface,
            })
        })
        .collect()
    };
    Theme {
        colors,
        heading_fonts: collection(fonts.and_then(|f| f.major_font.as_deref())),
        body_fonts: collection(fonts.and_then(|f| f.minor_font.as_deref())),
    }
}

/// The deck's masters with their themes and slide layouts, lengths in `unit`: the placeholders'
/// capacities from `measures`, the scheme colours' uses from `uses`.
fn masters_of(
    deck_model: &DeckModel,
    unit: AuthoringUnit,
    measures: &[PlaceholderMeasure],
    uses: &BTreeMap<String, usize>,
) -> Vec<MasterInfo> {
    let deck = &deck_model.deck;
    deck.masters
        .iter()
        .enumerate()
        .map(|(mi, m)| {
            let master_scope = Scope::master(deck, mi).ok();
            let layouts = m
                .layouts
                .iter()
                .enumerate()
                .map(|(li, l)| {
                    let scope = Scope::layout(deck, mi, li).ok();
                    let c_sld = l.layout.c_sld.as_deref();
                    LayoutInfo {
                        id: l.key.clone(),
                        name: c_sld.and_then(|c| c.name.clone()),
                        kind: l.layout.type_.as_ref().map(Value::format),
                        placeholders: placeholders(
                            c_sld.and_then(|c| c.sp_tree.as_deref()),
                            scope.as_ref(),
                            PartRef::Layout {
                                master: mi,
                                layout: li,
                            },
                            measures,
                            unit,
                        ),
                    }
                })
                .collect();
            let c_sld = m.master.c_sld.as_deref();
            MasterInfo {
                id: m.key.clone(),
                name: c_sld.and_then(|c| c.name.clone()),
                theme: theme(deck, mi, deck_model, uses),
                placeholders: placeholders(
                    c_sld.and_then(|c| c.sp_tree.as_deref()),
                    master_scope.as_ref(),
                    PartRef::Master(mi),
                    measures,
                    unit,
                ),
                layouts,
            }
        })
        .collect()
}

/// The masters of a built deck as its context gives them ([`DeckContext::masters`]) but for
/// what is measured or counted: no placeholder has a default size, an autofit or a capacity,
/// and no scheme colour has a use. `tree` is what the deck's sources evaluated to.
pub fn masters_unmeasured(built: &Built, tree: &Node) -> Vec<MasterInfo> {
    let model = DeckModel::of(built);
    masters_of(model, authoring_unit(tree), &[], &BTreeMap::new())
}

/// The key and the title of every slide of a built deck, in deck order, as its context gives
/// them.
pub fn slide_titles(built: &Built) -> Vec<(String, Option<String>)> {
    let slides = &DeckModel::of(built).deck.slides;
    slides
        .iter()
        .map(|s| (s.key.clone(), slide_title(&s.slide)))
        .collect()
}

/// The path of every slide element of the evaluated tree, by the key the deck gives the
/// slide: its JSX key, else `slide<n>` by its place among the deck's slides.
fn slide_paths(root: &Node) -> Vec<(ElementPath, String)> {
    slide_nodes(root)
        .into_iter()
        .map(|(node, key)| (node.path.clone(), key))
        .collect()
}

/// The key of the slide a diagnostic's element stands in.
fn slide_of<'k>(d: &Diagnostic, slides: &'k [(ElementPath, String)]) -> Option<&'k str> {
    let path = &d.element.as_ref()?.path;
    slides
        .iter()
        .find(|(slide, _)| path.0.starts_with(&slide.0))
        .map(|(_, key)| key.as_str())
}

/// The `policy` member of the deck config, once the config reads.
fn policy(files: &Files) -> Option<serde_json::Value> {
    deck_config(files).ok()?;
    let config: serde_json::Value = serde_json::from_slice(files.get(CONFIG)?).ok()?;
    config.get("policy").cloned()
}

fn convention(c: Convention, unit: AuthoringUnit) -> ConventionInfo {
    ConventionInfo {
        layout: c.layout,
        kind: c.placeholder.0,
        idx: c.placeholder.1,
        property: c.property.to_string(),
        background: c.background.map(str::to_string),
        value: (c.property != "frame").then_some(c.value),
        frame: c.frame.map(|f| {
            Rect::new(
                EmuRect {
                    x: f.x,
                    y: f.y,
                    cx: f.w,
                    cy: f.h,
                },
                unit,
            )
        }),
        count: c.count,
        of: c.of,
    }
}

/// The context of a built deck: `tree` is what its sources evaluated to, which names the
/// unit its lengths are written in and places its diagnostics on its slides; `files` are
/// the deck's files, which hold its config and its plan file; `fonts` the app font set its
/// text is measured in, by estimate where none is given.
pub fn describe_deck(
    built: &Built,
    tree: &Node,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
) -> DeckContext {
    describe_deck_of(
        built,
        tree,
        files,
        fonts,
        &Inventory::read(built, files, fonts),
    )
}

/// [`describe_deck`] with the deck's slides already read (`inventory`, of `built`).
pub fn describe_deck_of(
    built: &Built,
    tree: &Node,
    files: &Files,
    fonts: Option<&Arc<AppFonts>>,
    inventory: &Inventory<'_>,
) -> DeckContext {
    let measures = placeholder_measures(built, files, fonts);
    describe_deck_with(built, tree, files, inventory, &measures)
}

/// [`describe_deck_of`] with the placeholders already measured (`measures`, of `built`,
/// [`placeholder_measures`] or a [`MeasureCache`](typeslides_doc::MeasureCache)).
pub fn describe_deck_with(
    built: &Built,
    tree: &Node,
    files: &Files,
    inventory: &Inventory<'_>,
    measures: &[PlaceholderMeasure],
) -> DeckContext {
    let uses = scheme_uses(&DeckModel::of(built).deck);
    describe_deck_counted(built, tree, files, inventory, measures, &uses)
}

/// [`describe_deck_with`] with how many times the slides name each scheme colour counted
/// already (`uses`, [`scheme_uses`] of `built`'s deck, or a measure cache's).
pub(crate) fn describe_deck_counted(
    built: &Built,
    tree: &Node,
    files: &Files,
    inventory: &Inventory<'_>,
    measures: &[PlaceholderMeasure],
    uses: &BTreeMap<String, usize>,
) -> DeckContext {
    let deck_model = DeckModel::of(built);
    let deck = &deck_model.deck;
    let unit = authoring_unit(tree);
    let slide_size = deck
        .presentation
        .sld_sz
        .as_deref()
        .map(|s| Size::new(emu(s.cx), emu(s.cy), unit));
    let masters = masters_of(deck_model, unit, measures, uses);
    let paths = slide_paths(tree);
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for d in &built.diagnostics {
        if let Some(key) = slide_of(d, &paths) {
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let slides = deck
        .slides
        .iter()
        .map(|s| {
            let tree = s.slide.c_sld.as_deref().and_then(|c| c.sp_tree.as_deref());
            let filled = placed(tree)
                .into_iter()
                .filter_map(|(_, node)| {
                    let ph = node.placeholder()?;
                    Some(FilledPlaceholder {
                        kind: placeholder_type(ph),
                        idx: ph.idx,
                    })
                })
                .collect();
            SlideInfo {
                key: s.key.clone(),
                layout: s.layout.clone(),
                title: slide_title(&s.slide),
                placeholders: filled,
                diagnostics: counts.get(s.key.as_str()).copied().unwrap_or(0),
            }
        })
        .collect();
    let plan = files.contains_key(PLAN).then(|| {
        let check = check_plan(files, built);
        PlanContext {
            plan: check.plan,
            diagnostics: check.diagnostics,
        }
    });
    let glossary = read_glossary(files, GLOSSARY).ok().flatten();
    DeckContext {
        unit,
        slide_size,
        masters,
        slides,
        conventions: conventions_of(inventory)
            .into_iter()
            .map(|c| convention(c, unit))
            .collect(),
        policy: policy(files),
        plan,
        glossary: glossary.clone(),
        glossary_pending: glossary_pending(glossary.as_ref()),
        variables: variables_of(files),
        variants: variants_of(files),
        data: built.data_files.clone(),
    }
}

/// Whether `glossary` has a term the missing word dictionary keeps from being matched.
fn glossary_pending(glossary: Option<&GlossaryFile>) -> bool {
    dictionary_state() == DictionaryState::Missing
        && glossary.is_some_and(|g| g.terms.iter().any(term_needs_dictionary))
}
