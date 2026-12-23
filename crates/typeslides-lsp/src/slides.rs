//! The presentation's part of the language server ([`Slides`]): the deck's analysis with its
//! layout report and context, what hover and the inlay hints say of an element, the
//! `deck-types-stale` finding, and the `typeslides/*` requests answered from a deck's build.

use std::sync::Arc;

#[cfg(feature = "server")]
use lsp_server::ErrorCode;
#[cfg(feature = "server")]
use serde::Deserialize;
#[cfg(feature = "server")]
use serde::de::DeserializeOwned;
#[cfg(feature = "server")]
use serde_json::Value;
use typecore_author::position;
use typecore_doc::{Built, Changed, DocumentFaces, Files};
use typecore_font::AppFonts;
#[cfg(feature = "server")]
use typecore_lang::get_component;
use typecore_lang::{ProductLang, Wants};
use typecore_model::language::{Catalog, Said};
use typecore_registry::{Applicability, Code, Diagnostic, Fix, Source, SourceEdit};
use typeslides_doc::fix_kinds::WRITE_DECK_TYPES;
use typeslides_doc::{DECK_TYPES, DeckModel, ENTRY, deck_types_of};
use typeslides_lang::{
    Analyser, Analysis, DeckContext, ElementReport, LayoutReport, SLIDES_LANG, Snapshot,
};
#[cfg(feature = "server")]
use typeslides_lang::{diff_report, search_components};
#[cfg(feature = "server")]
use typeslides_registry::plan::Relation;
use typeslides_registry::{PRESENTATION_COMPONENTS, Registry};

use std::collections::{BTreeMap, BTreeSet};

use typeslides_author::RUNTIME_SOURCE as RUNTIME;
use typeslides_registry::meta::{Accept, ChildRule, PropGroup, PropSource, Tier, TsType};

use crate::values::PRESENTATION_COMPLETION;
#[cfg(feature = "server")]
use lsp_types::request::{
    DocumentSymbolRequest, GotoDefinition, Rename, Request as _, WorkspaceSymbolRequest,
};
use typecore_lsp::{ChildOption, ProductCompletion};

#[cfg(feature = "server")]
use crate::navigation;
#[cfg(feature = "server")]
use lsp_server::Connection;
use typecore_lsp::{Analysed, ChildOptions, LspProduct, PropField, TagSnippet};
#[cfg(feature = "server")]
use typecore_lsp::{
    Answer, Decks, HISTORY, Host, Options, ProductRequest, ServeError, ServerRequest, invalid,
    json, serve_product,
};

#[cfg(feature = "server")]
/// `typeslides/built`, the server's notification that a deck was built.
pub const BUILT: &str = "typeslides/built";
#[cfg(feature = "server")]
/// `typeslides/allowedChildren`.
pub const ALLOWED_CHILDREN: &str = "typeslides/allowedChildren";
#[cfg(feature = "server")]
/// `typeslides/render`.
pub const RENDER: &str = "typeslides/render";
#[cfg(feature = "server")]
/// `typeslides/describeDeck`.
pub const DESCRIBE_DECK: &str = "typeslides/describeDeck";
#[cfg(feature = "server")]
/// `typeslides/layoutReport`.
pub const LAYOUT_REPORT: &str = "typeslides/layoutReport";
#[cfg(feature = "server")]
/// `typeslides/catalog`.
pub const CATALOG: &str = "typeslides/catalog";

#[cfg(feature = "server")]
/// The deck a request is about, by its root folder; the only open deck when left out.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckParams {
    pub root: Option<String>,
}

#[cfg(feature = "server")]
/// `typeslides/layoutReport`'s arguments.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutReportParams {
    pub root: Option<String>,
    /// One slide's report, by its key.
    pub slide: Option<String>,
    /// The build (`typeslides/built`'s `version`) to answer the difference from.
    pub since_version: Option<u64>,
}

#[cfg(feature = "server")]
/// `typeslides/catalog`'s arguments: a search or a component's card page.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogParams {
    pub search: Option<String>,
    pub name: Option<String>,
    pub page: Option<usize>,
    pub all: Option<bool>,
    pub limit: Option<usize>,
    /// Only the components that draw this relation.
    pub relation: Option<Relation>,
}

/// The presentation's part of the language server.
pub struct Slides {
    /// The presentation's components, which the completions and the catalog request read.
    pub(crate) registry: Registry,
}

impl Default for Slides {
    fn default() -> Self {
        Slides {
            registry: Registry::new(&PRESENTATION_COMPONENTS),
        }
    }
}

#[cfg(feature = "server")]
fn take<T: DeserializeOwned>(params: Value) -> Result<T, (ErrorCode, String)> {
    serde_json::from_value(params).map_err(|e| invalid(e.to_string()))
}

#[cfg(feature = "server")]
fn describe(_: &Slides, decks: &Decks<'_, Slides>, params: Value) -> Answer {
    let p: DeckParams = take(params)?;
    let deck = decks.named(p.root.as_deref())?;
    let context = deck.context()?;
    Ok(serde_json::to_value(context.clone()).unwrap_or(Value::Null))
}

#[cfg(feature = "server")]
fn layout_report(_: &Slides, decks: &Decks<'_, Slides>, params: Value) -> Answer {
    let p: LayoutReportParams = take(params)?;
    let deck = decks.named(p.root.as_deref())?;
    let (report, diagnostics) = deck.layout()?;
    if let Some(since) = p.since_version {
        let before = deck.kept(since).ok_or_else(|| {
            invalid(format!(
                "build {since} is not among the last {HISTORY} builds kept"
            ))
        })?;
        let after = Snapshot::new(report, diagnostics);
        let mut diff = diff_report(before, &after);
        if let Some(slide) = &p.slide {
            diff.changed.retain(|c| &c.slide == slide);
        }
        return Ok(serde_json::to_value(diff).unwrap_or(Value::Null));
    }
    let mut report = report.clone();
    if let Some(slide) = &p.slide {
        report.slides.retain(|s| &s.key == slide);
    }
    Ok(serde_json::to_value(report).unwrap_or(Value::Null))
}

#[cfg(feature = "server")]
fn catalog(slides: &Slides, _: &Decks<'_, Slides>, params: Value) -> Answer {
    let p: CatalogParams = take(params)?;
    let value = match (p.name, p.search) {
        (Some(name), _) => {
            let page = get_component(&slides.registry, &name, p.page.unwrap_or(1))
                .map_err(|e| invalid(e.to_string()))?;
            serde_json::to_value(page)
        }
        (None, Some(search)) => serde_json::to_value(search_components(
            &slides.registry,
            &search,
            p.relation,
            p.all.unwrap_or(false),
            p.limit.unwrap_or(20),
        )),
        (None, None) => return Err(invalid("give `search` or `name`")),
    };
    Ok(value.unwrap_or(Value::Null))
}

#[cfg(feature = "server")]
/// The presentation's navigation, answered over the server.
const SERVER_REQUESTS: [ServerRequest<Slides>; 4] = [
    ServerRequest {
        method: GotoDefinition::METHOD,
        answer: |server, params| json(navigation::definition(server, take(params)?)),
    },
    ServerRequest {
        method: Rename::METHOD,
        answer: |server, params| json(navigation::rename(server, take(params)?)),
    },
    ServerRequest {
        method: DocumentSymbolRequest::METHOD,
        answer: |server, params| json(navigation::document_symbols(server, take(params)?)),
    },
    ServerRequest {
        method: WorkspaceSymbolRequest::METHOD,
        answer: |server, params| json(navigation::workspace_symbols(server, take(params)?)),
    },
];

#[cfg(feature = "server")]
/// The requests the presentation answers from a deck's build.
const REQUESTS: [ProductRequest<Slides>; 3] = [
    ProductRequest {
        method: DESCRIBE_DECK,
        answer: describe,
    },
    ProductRequest {
        method: LAYOUT_REPORT,
        answer: layout_report,
    },
    ProductRequest {
        method: CATALOG,
        answer: catalog,
    },
];

/// The layout report's records of the element starting at a source position of the build.
fn reports<'r>(
    layout: &'r LayoutReport,
    file: &str,
    line: u32,
    column: u32,
) -> Vec<&'r ElementReport> {
    layout
        .slides
        .iter()
        .flat_map(|s| &s.elements)
        .filter(|e| {
            e.source
                .as_ref()
                .is_some_and(|s| s.file == file && s.line == line && s.column == column)
        })
        .collect()
}

static WORDS: Catalog = Catalog::new(
    &[include_str!("../strings/en/lsp.ftl")],
    &[include_str!("../strings/ko/lsp.ftl")],
);

/// The presentation language server's words (`strings/<tag>/lsp.ftl`).
pub(crate) fn words() -> &'static Catalog {
    &WORDS
}

/// The message `key` of the server's words with the text `values` in its placeables.
pub(crate) fn said(key: &'static str, values: Vec<(&'static str, String)>) -> Said {
    values
        .into_iter()
        .fold(Said::new(words, key), |s, (name, value)| {
            s.with(name, value)
        })
}

/// What placed an element, as the layout report names it (`layout`, `frame`, `placeholder`).
fn placed_by(token: &str) -> Said {
    match token {
        "layout" => said("hover-placed-layout", Vec::new()),
        "frame" => said("hover-placed-frame", Vec::new()),
        "placeholder" => said("hover-placed-placeholder", Vec::new()),
        other => said("hover-token", vec![("token", other.to_string())]),
    }
}

/// Why an element must be rendered to be judged, as the layout report names it.
fn render_reason(token: &str) -> Said {
    match token {
        "chart" => said("hover-reason-chart", Vec::new()),
        "smartart" => said("hover-reason-smartart", Vec::new()),
        "picture-effect" => said("hover-reason-picture-effect", Vec::new()),
        "transform" => said("hover-reason-transform", Vec::new()),
        "kept-warning" => said("hover-reason-kept-warning", Vec::new()),
        "background-not-solid" => said("hover-reason-background-not-solid", Vec::new()),
        other => said("hover-token", vec![("token", other.to_string())]),
    }
}

/// A length or a size as shown: to two decimals, trailing zeros left out.
fn shown(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `12 × 3.2 cm · 3 lines`.
fn summary(e: &ElementReport) -> Option<Said> {
    let f = e.frame.as_ref()?;
    let mut values = vec![
        ("width", shown(f.width)),
        ("height", shown(f.height)),
        ("unit", f.unit.as_str().to_string()),
    ];
    let key = match &e.text {
        None => "inlay-frame",
        Some(t) => {
            if t.lines != 1 {
                values.push(("lines", t.lines.to_string()));
            }
            if t.overflow_lines > 0 {
                values.push(("over", t.overflow_lines.to_string()));
            }
            match (t.lines == 1, t.overflow_lines > 0) {
                (true, false) => "inlay-frame-one",
                (false, false) => "inlay-frame-other",
                (true, true) => "inlay-frame-one-over",
                (false, true) => "inlay-frame-other-over",
            }
        }
    };
    Some(said(key, values))
}

impl LspProduct for Slides {
    type Layout = LayoutReport;
    type Context = DeckContext;
    type History = Snapshot;
    type Analyser = Analyser;

    fn lang(&self) -> &'static dyn ProductLang {
        &SLIDES_LANG
    }

    fn completion(&self) -> ProductCompletion<Slides> {
        PRESENTATION_COMPLETION
    }

    fn server_name(&self) -> &'static str {
        "typeslides lsp"
    }

    fn server_version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn diagnostic_source(&self) -> &'static str {
        "typeslides"
    }

    fn settings_section(&self) -> &'static str {
        "typeslides"
    }

    fn method_prefix(&self) -> &'static str {
        "typeslides/"
    }

    fn earlier_method_prefixes(&self) -> &'static [&'static str] {
        &["slideglance/"]
    }

    fn earlier_settings_sections(&self) -> &'static [&'static str] {
        &["slideglance"]
    }

    fn analyser(&self) -> Analyser {
        Analyser::default()
    }

    fn analyse(
        &self,
        analyser: &mut Analyser,
        changed: &Changed,
        files: &Files,
        fonts: Option<&Arc<AppFonts>>,
    ) -> Analysed<LayoutReport, DeckContext> {
        let wants = Wants {
            layout: true,
            context: true,
        };
        let Analysis {
            run,
            layout,
            context,
        } = analyser.analyse(changed, files, ENTRY, fonts, wants);
        Analysed {
            run,
            layout,
            context,
        }
    }

    fn document_faces<'a>(&self, analyser: &'a mut Analyser) -> &'a mut DocumentFaces {
        analyser.deck_faces()
    }

    fn stale(&self, files: &Files, built: &Built) -> Option<Diagnostic> {
        types_stale(files, built)
    }

    fn part_named(&self, built: &Built, key: &str) -> Option<usize> {
        DeckModel::of(built)
            .deck
            .slides
            .iter()
            .position(|s| s.key == key)
    }

    fn history(&self, layout: &LayoutReport, diagnostics: &[Arc<Diagnostic>]) -> Snapshot {
        Snapshot::new(layout, diagnostics)
    }

    fn hover(
        &self,
        layout: &LayoutReport,
        name: &str,
        file: &str,
        line: u32,
        column: u32,
    ) -> Option<Vec<Said>> {
        let found = reports(layout, file, line, column);
        let first = found.first()?;
        let mut lines = Vec::new();
        let expanded = first
            .component
            .as_ref()
            .filter(|c| c.as_str() != name)
            .map(|c| format!(" → {c}"))
            .unwrap_or_default();
        let path = first
            .path
            .as_ref()
            .map(|p| format!(" `{p}`"))
            .unwrap_or_default();
        lines.push(said(
            "hover-name",
            vec![
                ("name", name.to_string()),
                ("expanded", expanded),
                ("path", path),
            ],
        ));
        if found.len() > 1 {
            lines.push(said(
                "hover-made-several",
                vec![("count", found.len().to_string())],
            ));
        }
        if let Some(f) = &first.frame {
            lines.push(
                said(
                    "hover-frame",
                    vec![
                        ("x", shown(f.x)),
                        ("y", shown(f.y)),
                        ("width", shown(f.width)),
                        ("height", shown(f.height)),
                        ("unit", f.unit.as_str().to_string()),
                    ],
                )
                .with_said("placed", placed_by(&first.placed_by)),
            );
        }
        if let Some((kind, idx)) = &first.placeholder {
            lines.push(said(
                "hover-placeholder",
                vec![
                    ("kind", kind.clone()),
                    ("idx", idx.map(|i| format!(" idx {i}")).unwrap_or_default()),
                ],
            ));
        }
        if let Some(t) = &first.text {
            let mut values = vec![("capacity", t.capacity.to_string())];
            if t.lines != 1 {
                values.push(("lines", t.lines.to_string()));
            }
            if t.overflow_lines > 0 {
                values.push(("past", t.overflow_lines.to_string()));
            }
            let key = match (t.lines == 1, t.overflow_lines > 0) {
                (true, false) => "hover-text-one",
                (false, false) => "hover-text-other",
                (true, true) => "hover-text-one-past",
                (false, true) => "hover-text-other-past",
            };
            lines.push(said(key, values));
            let drawn = (t.autofit_size - t.applied_size).abs() > 0.01;
            let (key, mut values) = match (t.authored_size, &t.size_from) {
                (Some(a), _) => ("hover-size-written", vec![("size", shown(a))]),
                (None, Some(from)) => (
                    "hover-size-inherited-from",
                    vec![("size", shown(t.applied_size)), ("from", from.clone())],
                ),
                (None, None) => (
                    "hover-size-inherited",
                    vec![("size", shown(t.applied_size))],
                ),
            };
            let key = if drawn {
                values.push(("drawn", shown(t.autofit_size)));
                match key {
                    "hover-size-written" => "hover-size-written-drawn",
                    "hover-size-inherited-from" => "hover-size-inherited-from-drawn",
                    _ => "hover-size-inherited-drawn",
                }
            } else {
                key
            };
            lines.push(said(key, values));
            if let Some(fit) = t.fitting_size {
                lines.push(said("hover-fits", vec![("size", shown(fit))]));
            }
            for font in &t.fonts {
                if let Some(sub) = &font.substitute {
                    lines.push(said(
                        "hover-font-substitute",
                        vec![
                            ("requested", font.requested.clone()),
                            ("substitute", sub.clone()),
                        ],
                    ));
                }
            }
        }
        for edge in &first.off_slide {
            let key = match edge.edge.as_str() {
                "left" => "hover-past-left",
                "top" => "hover-past-top",
                "right" => "hover-past-right",
                _ => "hover-past-bottom",
            };
            lines.push(said(
                key,
                vec![
                    ("distance", shown(edge.distance.value)),
                    ("unit", edge.distance.unit.as_str().to_string()),
                ],
            ));
        }
        if !first.render_reasons.is_empty() {
            let reasons = first
                .render_reasons
                .iter()
                .map(|r| render_reason(r))
                .collect();
            lines.push(said("hover-render-to-judge", Vec::new()).with_list("reasons", reasons));
        }
        Some(lines)
    }

    fn inlay(&self, layout: &LayoutReport, file: &str, line: u32, column: u32) -> Option<Said> {
        reports(layout, file, line, column)
            .first()
            .and_then(|e| summary(e))
    }

    fn component_named(&self, tag: &str) -> Option<String> {
        self.registry.meta(tag).map(|m| m.name.into_owned())
    }

    fn child_options(&self, component: &str, siblings: &[String]) -> Option<ChildOptions> {
        let registry = &self.registry;
        let accepted = registry.accepted(component)?;
        let mut remaining: BTreeMap<String, u32> = BTreeMap::new();
        let mut full: BTreeSet<String> = BTreeSet::new();
        let mut open: BTreeSet<String> = BTreeSet::new();
        if let Some(meta) = registry.meta(component)
            && let ChildRule::Slots(slots) = meta.children
        {
            for slot in slots {
                let names: Vec<&str> = slot
                    .accept
                    .iter()
                    .filter_map(|a| match a {
                        Accept::Component(n) => Some(*n),
                        _ => None,
                    })
                    .collect();
                let takes = |s: &str| {
                    names.contains(&s)
                        || registry
                            .meta(s)
                            .and_then(|m| m.expands_to)
                            .is_some_and(|e| names.contains(&e))
                };
                let filled =
                    u32::try_from(siblings.iter().filter(|s| takes(s)).count()).unwrap_or(u32::MAX);
                for n in &names {
                    match slot.max {
                        Some(max) if filled >= max => {
                            full.insert((*n).to_string());
                        }
                        Some(max) => {
                            open.insert((*n).to_string());
                            let left = max - filled;
                            remaining
                                .entry((*n).to_string())
                                .and_modify(|r| *r = (*r).max(left))
                                .or_insert(left);
                        }
                        None => {
                            open.insert((*n).to_string());
                        }
                    }
                }
            }
        }
        let mut children: Vec<ChildOption> = accepted
            .components
            .iter()
            .filter(|n| !full.contains(*n) || open.contains(*n))
            .filter_map(|n| {
                let meta = registry.meta(n)?;
                Some(ChildOption {
                    name: n.clone(),
                    tier: meta.tier.as_str().to_string(),
                    remaining: remaining.get(n).copied(),
                })
            })
            .collect();
        children.sort_by_key(|c| (self.tier_rank(&c.tier), c.name.clone()));
        Some(ChildOptions {
            children,
            text: accepted.text,
        })
    }

    fn tier_name(&self, tier: &str) -> Said {
        match tier {
            "authoring" => said("tier-authoring", Vec::new()),
            "primitive" => said("tier-primitive", Vec::new()),
            "preserved" => said("tier-preserved", Vec::new()),
            other => said("hover-token", vec![("token", other.to_string())]),
        }
    }

    fn tier_rank(&self, tier: &str) -> u8 {
        match tier {
            "authoring" => 0,
            "primitive" => 1,
            _ => 2,
        }
    }

    fn tag_snippet(&self, name: &str) -> Option<TagSnippet> {
        let meta = self.registry.meta(name)?;
        let declared = match meta.props {
            PropSource::Declared(list) | PropSource::DeclaredOver { declared: list, .. } => list,
            PropSource::Schema(_) => &[],
        };
        let mut snippet = name.to_string();
        for (i, prop) in declared
            .iter()
            .filter(|p| p.group == PropGroup::Required)
            .enumerate()
        {
            let n = i + 1;
            match prop.ts {
                TsType::Name("string") | TsType::Name("LayoutId") | TsType::Literals(_) => {
                    snippet.push_str(&format!(" {}=\"${n}\"", prop.name));
                }
                _ => snippet.push_str(&format!(" {}={{${n}}}", prop.name)),
            }
        }
        match meta.children {
            ChildRule::None => snippet.push_str(" />"),
            _ => snippet.push_str(&format!(">$0</{}>", name)),
        }
        let source = match (meta.tier, meta.area) {
            (Tier::Authoring, _) => RUNTIME.to_string(),
            (Tier::Primitive, Some(area)) => format!("{RUNTIME}/primitives/{}", area.as_str()),
            (Tier::Primitive, None) => RUNTIME.to_string(),
            (Tier::Preserved, _) => format!("{RUNTIME}/preserved"),
        };
        Some(TagSnippet { snippet, source })
    }

    fn prop_fields(&self, component: &str, path: &[&str]) -> Option<Vec<PropField>> {
        let fields = self.registry.prop_fields(component, path)?;
        Some(
            fields
                .into_iter()
                .map(|f| PropField {
                    name: f.name,
                    ts: f.ts,
                    optional: f.optional,
                    doc: f.doc,
                })
                .collect(),
        )
    }

    #[cfg(feature = "server")]
    fn server_requests(&self) -> &[ServerRequest<Slides>] {
        &SERVER_REQUESTS
    }

    #[cfg(feature = "server")]
    fn requests(&self) -> &[ProductRequest<Slides>] {
        &REQUESTS
    }

    fn lenses(&self) -> (Vec<(Said, &'static str)>, &'static str) {
        (
            vec![
                (said("lens-render", Vec::new()), "typeslides.render"),
                (
                    said("lens-layout-report", Vec::new()),
                    "typeslides.layoutReport",
                ),
            ],
            "slide",
        )
    }
}

/// `deck-types-stale` where the deck holds `.typeslides/deck.d.ts` and its text is not the
/// declarations its build gives, with the fix that writes them.
pub(crate) fn types_stale(files: &Files, built: &Built) -> Option<Diagnostic> {
    let held = String::from_utf8_lossy(files.get(DECK_TYPES)?);
    let deck_model = DeckModel::of(built);
    let fresh = deck_types_of(files, &deck_model.deck);
    if held == fresh {
        return None;
    }
    let (end_line, end_column) = position(&held, held.len());
    let mut d = Diagnostic::new(
        Code::DeckTypesStale,
        format!(
            "{DECK_TYPES} does not hold the slide layout ids and theme colors the deck now \
             defines; write it again (typeslides types)"
        ),
    )
    .at(Some(Source {
        file: DECK_TYPES.to_string(),
        line: 1,
        column: 1,
        end_line: 1,
        end_column: 1,
    }));
    d.fixes.push(Fix::new(
        WRITE_DECK_TYPES,
        &[("file", DECK_TYPES)],
        vec![SourceEdit {
            file: DECK_TYPES.to_string(),
            line: 1,
            column: 1,
            end_line,
            end_column,
            text: fresh,
            create: false,
            delete: false,
        }],
        Applicability::MachineApplicable,
    ));
    Some(d)
}

#[cfg(feature = "server")]
/// Runs the presentation's server over `connection` until the client exits.
pub fn serve(
    connection: &Connection,
    host: Arc<dyn Host>,
    options: Options,
) -> Result<(), ServeError> {
    serve_product(connection, host, options, Slides::default())
}
