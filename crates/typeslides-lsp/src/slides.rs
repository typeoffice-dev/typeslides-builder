//! The presentation's part of the language server ([`Slides`]): the deck's analysis with its
//! layout report and context, what hover and the inlay hints say of an element, the
//! `deck-types-stale` finding, and the `typeslides/*` requests answered from a deck's build.

use std::sync::Arc;

use lsp_server::ErrorCode;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use typecore_author::position;
use typecore_doc::{Built, Changed, DocumentFaces, Files};
use typecore_font::AppFonts;
use typecore_lang::{ProductLang, Wants, get_component};
use typecore_registry::{Applicability, Code, Diagnostic, Fix, Source, SourceEdit};
use typeslides_doc::{DECK_TYPES, DeckModel, ENTRY, deck_types_of};
use typeslides_lang::{
    Analyser, Analysis, DeckContext, ElementReport, LayoutReport, SLIDES_LANG, Snapshot,
    diff_report, search_components,
};
use typeslides_registry::plan::Relation;
use typeslides_registry::{PRESENTATION_COMPONENTS, Registry};

use std::collections::{BTreeMap, BTreeSet};

use typeslides_author::RUNTIME_SOURCE as RUNTIME;
use typeslides_registry::meta::{Accept, ChildRule, PropGroup, PropSource, Tier, TsType};

use crate::values::PRESENTATION_COMPLETION;
use lsp_types::request::{
    DocumentSymbolRequest, GotoDefinition, Rename, Request as _, WorkspaceSymbolRequest,
};
use typecore_lsp::{ChildOption, ProductCompletion};

use crate::navigation;
use lsp_server::Connection;
use typecore_lsp::{
    Analysed, Answer, ChildOptions, Decks, HISTORY, Host, LspProduct, Options, ProductRequest,
    PropField, ServeError, ServerRequest, TagSnippet, invalid, json, serve_product,
};

/// `typeslides/built`, the server's notification that a deck was built.
pub const BUILT: &str = "typeslides/built";
/// `typeslides/allowedChildren`.
pub const ALLOWED_CHILDREN: &str = "typeslides/allowedChildren";
/// `typeslides/render`.
pub const RENDER: &str = "typeslides/render";
/// `typeslides/describeDeck`.
pub const DESCRIBE_DECK: &str = "typeslides/describeDeck";
/// `typeslides/layoutReport`.
pub const LAYOUT_REPORT: &str = "typeslides/layoutReport";
/// `typeslides/catalog`.
pub const CATALOG: &str = "typeslides/catalog";

/// The deck a request is about, by its root folder; the only open deck when left out.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckParams {
    pub root: Option<String>,
}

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

fn take<T: DeserializeOwned>(params: Value) -> Result<T, (ErrorCode, String)> {
    serde_json::from_value(params).map_err(|e| invalid(e.to_string()))
}

fn describe(_: &Slides, decks: &Decks<'_, Slides>, params: Value) -> Answer {
    let p: DeckParams = take(params)?;
    let deck = decks.named(p.root.as_deref())?;
    let context = deck.context()?;
    Ok(serde_json::to_value(context.clone()).unwrap_or(Value::Null))
}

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

/// A length or a size as shown: to two decimals, trailing zeros left out.
fn shown(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `12 × 3.2 cm · 3 lines`.
fn summary(e: &ElementReport) -> Option<String> {
    let f = e.frame.as_ref()?;
    let mut s = format!(
        "{} × {} {}",
        shown(f.width),
        shown(f.height),
        f.unit.as_str()
    );
    if let Some(t) = &e.text {
        s.push_str(&format!(
            " · {} line{}",
            t.lines,
            if t.lines == 1 { "" } else { "s" }
        ));
        if t.overflow_lines > 0 {
            s.push_str(&format!(" · {} over", t.overflow_lines));
        }
    }
    Some(s)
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
    ) -> Option<Vec<String>> {
        let found = reports(layout, file, line, column);
        let first = found.first()?;
        let mut lines = Vec::new();
        let expanded = first
            .component
            .as_ref()
            .filter(|c| c.as_str() != name)
            .map(|c| format!(" → {c}"))
            .unwrap_or_default();
        lines.push(format!(
            "**{}**{expanded}{}",
            name,
            first
                .path
                .as_ref()
                .map(|p| format!(" `{p}`"))
                .unwrap_or_default()
        ));
        if found.len() > 1 {
            lines.push(format!(
                "{} elements are made here; the first:",
                found.len()
            ));
        }
        if let Some(f) = &first.frame {
            lines.push(format!(
                "at {}, {} · {} × {} {} (placed by {})",
                shown(f.x),
                shown(f.y),
                shown(f.width),
                shown(f.height),
                f.unit.as_str(),
                first.placed_by
            ));
        }
        if let Some((kind, idx)) = &first.placeholder {
            lines.push(format!(
                "placeholder {kind}{}",
                idx.map(|i| format!(" idx {i}")).unwrap_or_default()
            ));
        }
        if let Some(t) = &first.text {
            lines.push(format!(
                "{} line{}, the box holds {}{}",
                t.lines,
                if t.lines == 1 { "" } else { "s" },
                t.capacity,
                if t.overflow_lines > 0 {
                    format!(" ({} past it)", t.overflow_lines)
                } else {
                    String::new()
                }
            ));
            let size = match t.authored_size {
                Some(a) => format!("size {} pt as written", shown(a)),
                None => match &t.size_from {
                    Some(from) => {
                        format!("size {} pt inherited from {from}", shown(t.applied_size))
                    }
                    None => format!("size {} pt inherited", shown(t.applied_size)),
                },
            };
            lines.push(if (t.autofit_size - t.applied_size).abs() > 0.01 {
                format!("{size}, drawn at {} pt", shown(t.autofit_size))
            } else {
                size
            });
            if let Some(fit) = t.fitting_size {
                lines.push(format!("fits its box at {} pt", shown(fit)));
            }
            for font in &t.fonts {
                if let Some(sub) = &font.substitute {
                    lines.push(format!("{} measured in {sub}", font.requested));
                }
            }
        }
        for edge in &first.off_slide {
            lines.push(format!(
                "past the {} edge by {} {}",
                edge.edge,
                shown(edge.distance.value),
                edge.distance.unit.as_str()
            ));
        }
        if !first.render_reasons.is_empty() {
            lines.push(format!(
                "render to judge: {}",
                first.render_reasons.join(", ")
            ));
        }
        Some(lines)
    }

    fn inlay(&self, layout: &LayoutReport, file: &str, line: u32, column: u32) -> Option<String> {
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

    fn server_requests(&self) -> &[ServerRequest<Slides>] {
        &SERVER_REQUESTS
    }

    fn requests(&self) -> &[ProductRequest<Slides>] {
        &REQUESTS
    }

    fn lenses(&self) -> (&'static [(&'static str, &'static str)], &'static str) {
        (
            &[
                ("render", "typeslides.render"),
                ("layout report", "typeslides.layoutReport"),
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
    d.fixes.push(Fix {
        title: format!("Write {DECK_TYPES} again"),
        edits: vec![SourceEdit {
            file: DECK_TYPES.to_string(),
            line: 1,
            column: 1,
            end_line,
            end_column,
            text: fresh,
            create: false,
            delete: false,
        }],
        applicability: Applicability::MachineApplicable,
    });
    Some(d)
}

/// Runs the presentation's server over `connection` until the client exits.
pub fn serve(
    connection: &Connection,
    host: Arc<dyn Host>,
    options: Options,
) -> Result<(), ServeError> {
    serve_product(connection, host, options, Slides::default())
}
