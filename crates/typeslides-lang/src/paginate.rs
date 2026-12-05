//! Flowing a manuscript across pages (`docs/design/deck-inputs.md`, 「원고 쪽 나눔」): the
//! paragraphs of a text file are set into one text box per slide, the deck is built and
//! measured, and the page breaks move until every page fits and every page but the last is
//! full. The breaks are written as a TSX module the deck maps to slides. A plan is cached only
//! once it converged, keyed by everything its measurement read; a run stopped at the round
//! limit writes neither the module nor the cache and names the pages left unsettled.

use crate::SlidesQueryError;
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::thread;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use typecore_doc::Changed;
use typecore_doc::{Files, is_module};
use typecore_font::AppFonts;
use typecore_registry::{Child, Node};
use typeslides_doc::ENTRY;

use crate::{Analyser, LayoutReport};
use typecore_lang::QueryError;

/// The pagination settings, beside the deck's other dot files.
pub const PAGINATE: &str = ".typeslides/paginate.json";

/// The folder of the converged plans, one file per flow.
pub const PAGINATE_CACHE: &str = ".typeslides/paginate";

/// `.typeslides/paginate.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaginateFile {
    /// The manuscripts to flow, in the order they are paginated.
    pub flows: Vec<Flow>,
    /// The builds one flow may take before the run stops unconverged; at least 1.
    #[serde(default = "default_rounds")]
    #[schemars(range(min = 1))]
    pub max_rounds: usize,
}

fn default_rounds() -> usize {
    40
}

/// One manuscript flowed across the slides `<id>-1`, `<id>-2`, ...
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Flow {
    /// The prefix of the page slides' keys.
    pub id: String,
    /// The deck path of the text: paragraphs set apart by blank lines.
    pub manuscript: String,
    /// The deck path of the module written with the pages (`export const pages`).
    pub module: String,
    /// The key of the text box each page slide sets its paragraphs in.
    #[serde(default = "default_element")]
    pub element: String,
}

fn default_element() -> String {
    "flow".to_string()
}

/// How one flow ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum FlowStatus {
    /// Paginated in this run until it converged; the module and the cache were written.
    Converged,
    /// The cache held the plan for these inputs; the module was written from it.
    Cached,
    /// Stopped before converging; nothing was written.
    Unconverged,
}

/// Why a page is not settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Unsettled {
    /// Its text runs past its box.
    Overflow,
    /// The next page's first paragraph has not been found not to fit on it.
    NotFull,
    /// One paragraph alone runs past the box, so no break settles it.
    ParagraphTooLong,
    /// Its paragraphs have not been measured together yet.
    Unmeasured,
}

/// A page of an unconverged flow.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct UnsettledPage {
    /// Its place in the flow, from 1.
    pub page: usize,
    pub slide: String,
    pub reason: Unsettled,
    pub overflow_lines: usize,
    pub excerpt: String,
}

/// What `typeslides paginate` did with one flow.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct FlowReport {
    pub id: String,
    pub module: String,
    pub status: FlowStatus,
    /// The builds this run took for it; zero for a cached plan.
    pub rounds: usize,
    pub pages: usize,
    /// The paragraphs of each page.
    pub paragraphs: Vec<usize>,
    /// The cache key: SHA-256 of what the measurement read, in hex; empty for an unconverged
    /// flow.
    pub key: String,
    pub unsettled: Vec<UnsettledPage>,
}

/// The answer of `typeslides paginate`.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PaginateReport {
    pub flows: Vec<FlowReport>,
    /// The builds of the whole deck from nothing the run took (an engine evaluating every
    /// module), every thread's and the one reading the stored plans' keys together; the
    /// builds that follow one on the same thread are incremental and not counted. Zero where
    /// every plan was taken under the same files.
    pub builds: u64,
}

impl PaginateReport {
    /// Whether every flow has its pages.
    pub fn converged(&self) -> bool {
        self.flows
            .iter()
            .all(|f| f.status != FlowStatus::Unconverged)
    }
}

/// A converged plan as kept between runs, with what its rounds measured that a later run
/// starts from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoredPlan {
    /// The key of everything the measurement read but the manuscript ([`context_key`]).
    pub context: String,
    /// The paragraphs of each page.
    pub pages: Vec<Vec<String>>,
    /// The text rectangle of each page, width and height in EMU.
    pub areas: Vec<(i64, i64)>,
    /// The lines a text rectangle holds, where its text was measured to overflow it.
    pub capacity: Vec<((i64, i64), usize)>,
    /// The lines each paragraph took on a page of its own, in manuscript order, where measured.
    pub lines: Vec<Option<usize>>,
    /// The key of the deck's files as the plan was taken ([`files_key`]): where it is the
    /// same, the plan is taken without building the deck.
    #[serde(default)]
    pub files: String,
}

/// Where converged plans are kept between runs.
pub trait PlanCache {
    /// The plan stored for `flow`, whatever it was measured against.
    fn get(&self, flow: &str) -> Option<StoredPlan>;
    /// Stores the converged `plan` of `flow`.
    fn put(&mut self, flow: &str, plan: &StoredPlan);
}

/// What one run reads beyond the deck's files.
pub struct PaginateInputs<'a> {
    pub fonts: Option<&'a Arc<AppFonts>>,
    /// Names the font set the text is measured in (its files, the installed faces read or
    /// not, or the estimate), so a plan measured in one is never taken for another.
    pub measure: &'a str,
    /// The tool's version, so a plan another version measured is not taken.
    pub version: &'a str,
    /// Plans are computed again, the cache only written.
    pub full: bool,
    /// The flows paginated at once, each on its own thread with its own build; at least 1.
    pub jobs: usize,
}

/// The paragraphs of a manuscript: runs of lines set apart by blank lines, each run's lines
/// joined with a space and trimmed.
pub fn paragraphs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            if !current.is_empty() {
                out.push(current.join(" "));
                current.clear();
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        out.push(current.join(" "));
    }
    out
}

/// `text` as a TypeScript string literal on one line: JSON's escapes, which cover every
/// control character, and the line and paragraph separators JSON leaves as they are.
fn literal(text: &str) -> String {
    serde_json::to_string(text)
        .unwrap_or_default()
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// Why `path` is not a path inside the deck folder: a deck path is relative, its parts set
/// apart by `/`, none of them empty, `.` or `..`, and it names no drive or backslash path.
fn outside_deck(path: &str) -> Option<&'static str> {
    if path.is_empty() {
        return Some("is empty");
    }
    if path.starts_with('/') || path.contains('\\') || path.contains(':') {
        return Some("is not a relative deck path");
    }
    if path
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Some("has an empty, `.` or `..` part");
    }
    if path.chars().any(char::is_control) {
        return Some("holds a control character");
    }
    None
}

/// Checks the settings before anything is built or written: every flow id is one or more of
/// `A-Z a-z 0-9 _ -` and is the only flow with it, so it names a cache file and slide keys
/// alone; the manuscript and the module are paths inside the deck folder, the module a
/// `.tsx` file other than the manuscript.
pub fn check_settings(settings: &PaginateFile) -> Result<(), QueryError> {
    let refuse = |message: String| Err(SlidesQueryError::Paginate { message }.error());
    let mut ids = BTreeSet::new();
    for flow in &settings.flows {
        let id = &flow.id;
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return refuse(format!(
                "flow id {}: an id is one or more of A-Z, a-z, 0-9, _ and -",
                literal(id)
            ));
        }
        if !ids.insert(id.as_str()) {
            return refuse(format!("flow id {id} is given twice"));
        }
        for (field, path) in [("manuscript", &flow.manuscript), ("module", &flow.module)] {
            if let Some(why) = outside_deck(path) {
                return refuse(format!("flow {id}: {field} {} {why}", literal(path)));
            }
        }
        if !flow.module.ends_with(".tsx") {
            return refuse(format!(
                "flow {id}: module {} is not a .tsx file",
                literal(&flow.module)
            ));
        }
        if flow.module == flow.manuscript {
            return refuse(format!("flow {id}: the module is the manuscript"));
        }
    }
    if settings.max_rounds == 0 {
        return refuse("maxRounds is at least 1".to_string());
    }
    Ok(())
}

/// The module that holds `pages`, which the deck imports and maps to slides.
pub fn pages_module(flow: &Flow, pages: &[Vec<String>]) -> String {
    let mut out = format!(
        "// Written by `typeslides paginate` from the manuscript {}; run it again rather than edit this file.\n\
         export const pages: string[][] = [\n",
        literal(&flow.manuscript)
    );
    for page in pages {
        out.push_str("  [\n");
        for paragraph in page {
            let _ = writeln!(out, "    {},", literal(paragraph));
        }
        out.push_str("  ],\n");
    }
    out.push_str("];\n");
    out
}

/// Whether `node` is a page slide of `flow`: a `Slide` keyed `<id>-<n>`.
fn is_page(node: &Node, flow: &Flow) -> bool {
    node.component == "Slide"
        && node
            .key
            .as_deref()
            .and_then(|k| k.strip_prefix(flow.id.as_str()))
            .and_then(|k| k.strip_prefix('-'))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn holds_slide(node: &Node) -> bool {
    node.component == "Slide"
        || node.children.iter().any(|c| match c {
            Child::Node(n) => holds_slide(n),
            Child::Text(_) => false,
        })
}

/// Feeds `node` as evaluated to `part`: its component, key, props and children, its text
/// included. Where it was written is left out, so moving the source does not move the key.
fn evaluated(node: &Node, part: &mut impl FnMut(&[u8])) {
    part(node.component.as_bytes());
    part(format!("{:?} {:?}", node.key, node.props).as_bytes());
    part(&(node.children.len() as u64).to_le_bytes());
    for child in &node.children {
        match child {
            Child::Node(n) => evaluated(n, part),
            Child::Text(text) => {
                part(b"text");
                part(text.as_bytes());
            }
        }
    }
}

/// Feeds what builds `flow`'s page slides in the evaluated `node` to `part`: the page slides
/// and every subtree holding no slide (masters, layouts) as evaluated, and the component, key
/// and props of each node holding slides (the presentation, its sections), which every slide
/// under it inherits. The other slides are left out.
fn page_inputs(node: &Node, flow: &Flow, part: &mut impl FnMut(&[u8])) {
    if node.component == "Slide" {
        if is_page(node, flow) {
            evaluated(node, part);
        }
        return;
    }
    if !holds_slide(node) {
        evaluated(node, part);
        return;
    }
    part(node.component.as_bytes());
    part(format!("{:?} {:?}", node.key, node.props).as_bytes());
    for child in &node.children {
        if let Child::Node(n) = child {
            page_inputs(n, flow, part);
        }
    }
}

/// The key of what measuring `flow`'s pages read, from `tree`, the deck as evaluated with the
/// pages in place: the version, the measurement and the flow's settings; the page slides and
/// what they inherit, as evaluated ([`page_inputs`]); every module of the deck components and
/// kits, whose designs the build expands; and every deck file that is not a module (fonts,
/// pictures, data, the deck config). The modules are read through what they evaluated to, so
/// a module only another slide uses, and another flow's manuscript, module and pages, never
/// move it, nor do the pagination's own files. Two trees with the same pages in place give
/// the same key exactly when the page slides build alike.
pub fn context_key(
    tree: &Node,
    files: &Files,
    settings: &PaginateFile,
    flow: &Flow,
    measure: &str,
    version: &str,
) -> String {
    let flowed = |path: &str| flowed(settings, path);
    let mut hash = Sha256::new();
    let mut part = |bytes: &[u8]| {
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    };
    part(b"typeslides-paginate");
    part(version.as_bytes());
    part(measure.as_bytes());
    part(serde_json::to_string(flow).unwrap_or_default().as_bytes());
    page_inputs(tree, flow, &mut part);
    for (path, bytes) in files {
        let designs = path.starts_with("components/") || path.starts_with("kits/");
        if (designs || !is_module(path)) && !flowed(path) {
            part(path.as_bytes());
            part(bytes);
        }
    }
    hex(&hash.finalize())
}

/// Whether `path` is a flow's manuscript or module or one of the pagination's own files, none
/// of which is an input of another flow's pages.
fn flowed(settings: &PaginateFile, path: &str) -> bool {
    path == PAGINATE
        || path
            .strip_prefix(PAGINATE_CACHE)
            .is_some_and(|rest| rest.starts_with('/'))
        || settings
            .flows
            .iter()
            .any(|f| f.manuscript == path || f.module == path)
}

/// The key of every deck file `flow`'s pages can read, as bytes: the version, the
/// measurement, the flow's settings and manuscript, and every deck file but the flows'
/// manuscripts and modules and the pagination's own files. Where it is the one a plan was
/// taken under, the deck evaluates as it did then, so the plan's context holds without a
/// build; where it differs, the context is read from a build ([`context_key`]).
pub fn files_key(
    files: &Files,
    settings: &PaginateFile,
    flow: &Flow,
    measure: &str,
    version: &str,
) -> String {
    let mut hash = Sha256::new();
    let mut part = |bytes: &[u8]| {
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    };
    part(b"typeslides-paginate-files");
    part(version.as_bytes());
    part(measure.as_bytes());
    part(serde_json::to_string(flow).unwrap_or_default().as_bytes());
    part(files.get(&flow.manuscript).map_or(&[][..], Vec::as_slice));
    for (path, bytes) in files {
        if !flowed(settings, path) {
            part(path.as_bytes());
            part(bytes);
        }
    }
    hex(&hash.finalize())
}

/// The cache key of a flow: its context ([`context_key`]) and its manuscript.
pub fn plan_key(context: &str, manuscript: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(context.as_bytes());
    hash.update(manuscript);
    hex(&hash.finalize())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Paginates every flow of `settings` over `files`, writing each flow's module into `files` as
/// it converges or comes from the cache; an unconverged flow's module is left as it was.
///
/// A flow's pages are measured with every other flow's module as it was before the run, or,
/// for a flow whose module is not written yet, with its manuscript on one page, so the deck
/// builds: no flow's module is an input of another flow's pages ([`context_key`]), so the
/// flows are paginated on up to [`PaginateInputs::jobs`] threads, each with its own analyser
/// and copy of the files, and the report, the modules and the cache are the same whatever the
/// threads. The first flow in the settings' order that fails is the error.
///
/// A stored plan taken under the same files ([`files_key`]) holds its context without a
/// build; the other stored plans' contexts are read from one build with their pages in place.
/// A flow whose stored plan was measured in the same context and holds the manuscript's
/// paragraphs is taken as it is, so a run taking every flow from the cache builds at most
/// once. One measured in the same context over another manuscript
/// keeps its pages before the first paragraph that changed, proven fit and full as they were,
/// and measures from there on. One measured in another context gives the planner its breaks,
/// its boxes and its paragraphs' lines as estimates only, and every page is measured again.
/// Each round reads only the page slides from the first page not measured yet.
pub fn paginate(
    files: &mut Files,
    settings: &PaginateFile,
    inputs: &PaginateInputs<'_>,
    cache: &mut dyn PlanCache,
) -> Result<PaginateReport, QueryError> {
    check_settings(settings)?;
    let mut base = files.clone();
    for flow in &settings.flows {
        if !base.contains_key(&flow.module)
            && let Some(text) = files.get(&flow.manuscript)
        {
            let whole = paragraphs(&String::from_utf8_lossy(text));
            base.insert(
                flow.module.clone(),
                pages_module(flow, &[whole]).into_bytes(),
            );
        }
    }
    let stored: Vec<Option<StoredPlan>> = settings
        .flows
        .iter()
        .map(|flow| {
            if inputs.full {
                None
            } else {
                cache.get(&flow.id)
            }
        })
        .collect();
    let count = settings.flows.len();
    let mut outcomes: Vec<Option<Result<Outcome, QueryError>>> = (0..count).map(|_| None).collect();
    // A stored plan taken under the same files holds as it is. The others' contexts are
    // read from one build with every stored plan's pages in place: no flow's module is an
    // input of another flow's key, so each key is the one a build with only its own pages in
    // place gives.
    let builds = AtomicU64::new(0);
    let mut proven = vec![false; count];
    let cached = |flow: &Flow, plan: &StoredPlan, files: &Files, text: &[u8]| {
        let module = pages_module(flow, &plan.pages).into_bytes();
        let key = files_key(files, settings, flow, inputs.measure, inputs.version);
        let renewed = (plan.files != key).then(|| StoredPlan {
            files: key,
            ..plan.clone()
        });
        Outcome {
            report: FlowReport {
                id: flow.id.clone(),
                module: flow.module.clone(),
                status: FlowStatus::Cached,
                rounds: 0,
                pages: plan.pages.len(),
                paragraphs: plan.pages.iter().map(Vec::len).collect(),
                key: plan_key(&plan.context, text),
                unsettled: Vec::new(),
            },
            module: Some(module),
            stored: renewed,
        }
    };
    let holds = |flow: &Flow, plan: &StoredPlan| {
        base.get(&flow.manuscript)
            .is_some_and(|text| plan.pages.concat() == paragraphs(&String::from_utf8_lossy(text)))
    };
    for (index, (flow, plan)) in settings.flows.iter().zip(&stored).enumerate() {
        if let Some(plan) = plan
            && holds(flow, plan)
            && plan.files == files_key(&base, settings, flow, inputs.measure, inputs.version)
            && let Some(text) = base.get(&flow.manuscript)
        {
            proven[index] = true;
            outcomes[index] = Some(Ok(cached(flow, plan, &base, text)));
        }
    }
    let unread: Vec<usize> = (0..count)
        .filter(|&i| stored[i].is_some() && outcomes[i].is_none())
        .collect();
    // The build that read the keys, kept for the first flow left to paginate.
    let mut warm: Option<(Analyser, Files, Changed)> = None;
    if !unread.is_empty() {
        let mut probe = base.clone();
        for &index in &unread {
            let (flow, Some(plan)) = (&settings.flows[index], &stored[index]) else {
                continue;
            };
            probe.insert(
                flow.module.clone(),
                pages_module(flow, &plan.pages).into_bytes(),
            );
        }
        let mut analyser = Analyser::default();
        let built = analyser.layout_of_slides(&Changed::All, &probe, ENTRY, inputs.fonts, &[]);
        for &index in &unread {
            let (flow, Some(plan)) = (&settings.flows[index], &stored[index]) else {
                continue;
            };
            let (Ok(_), Some(tree)) = (&built, analyser.tree()) else {
                continue;
            };
            let context = context_key(tree, &probe, settings, flow, inputs.measure, inputs.version);
            proven[index] = context == plan.context;
            if proven[index]
                && holds(flow, plan)
                && let Some(text) = base.get(&flow.manuscript)
            {
                outcomes[index] = Some(Ok(cached(flow, plan, &base, text)));
            }
        }
        let changed = if built.is_ok() {
            Changed::Files(BTreeSet::new())
        } else {
            Changed::All
        };
        warm = Some((analyser, probe, changed));
    }
    for (index, flow) in settings.flows.iter().enumerate() {
        if let Some(Ok(Outcome {
            module: Some(module),
            ..
        })) = &outcomes[index]
        {
            base.insert(flow.module.clone(), module.clone());
        }
    }
    let pending: Vec<usize> = (0..count).filter(|&i| outcomes[i].is_none()).collect();
    let jobs = inputs.jobs.clamp(1, pending.len().max(1));
    let next = AtomicUsize::new(0);
    // Each thread paginates flows until none is left, the first from the build that read the
    // keys, where there was one: a flow's pages read no other flow's module, so the stored
    // pages the build set in place for the other flows change none of them.
    let work = |start: Option<(Analyser, Files, Changed)>| {
        let (mut analyser, mut files, mut changed) =
            start.unwrap_or_else(|| (Analyser::default(), base.clone(), Changed::All));
        let mut done = Vec::new();
        while let Some(&index) = pending.get(next.fetch_add(1, Ordering::Relaxed)) {
            let flow = &settings.flows[index];
            let outcome = paginate_flow(
                &mut files,
                &mut analyser,
                &mut changed,
                settings,
                flow,
                inputs,
                stored[index].as_ref().map(|plan| (plan, proven[index])),
            );
            done.push((index, outcome));
        }
        builds.fetch_add(analyser.work().full_evaluations, Ordering::Relaxed);
        done
    };
    let finished = if pending.is_empty() {
        Vec::new()
    } else {
        // The analyser stays on the thread that made it; the others start their own.
        thread::scope(|scope| {
            let workers: Vec<_> = (1..jobs).map(|_| scope.spawn(|| work(None))).collect();
            let mut finished = work(warm.take());
            for w in workers {
                finished.extend(
                    w.join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
                );
            }
            finished
        })
    };
    // The build that read the keys, where no flow went on from it.
    if let Some((analyser, _, _)) = &warm {
        builds.fetch_add(analyser.work().full_evaluations, Ordering::Relaxed);
    }
    for (index, outcome) in finished {
        outcomes[index] = Some(outcome);
    }
    let mut flows = Vec::with_capacity(count);
    for (flow, outcome) in settings.flows.iter().zip(outcomes) {
        let Some(outcome) = outcome else {
            continue;
        };
        let outcome = outcome?;
        if let Some(module) = outcome.module {
            files.insert(flow.module.clone(), module);
        }
        if let Some(plan) = &outcome.stored {
            cache.put(&flow.id, plan);
        }
        flows.push(outcome.report);
    }
    Ok(PaginateReport {
        flows,
        builds: builds.into_inner(),
    })
}

/// What paginating one flow gave: its report, the module to write and the plan to cache.
struct Outcome {
    report: FlowReport,
    module: Option<Vec<u8>>,
    stored: Option<StoredPlan>,
}

/// Paginates `flow` over `files` with `analyser`, which built `files` last, from `stored`, the
/// plan stored for it and whether it was measured in this run's context; the flow's
/// module in `files` is left as it was where the flow does not converge.
fn paginate_flow(
    files: &mut Files,
    analyser: &mut Analyser,
    changed: &mut Changed,
    settings: &PaginateFile,
    flow: &Flow,
    inputs: &PaginateInputs<'_>,
    stored: Option<(&StoredPlan, bool)>,
) -> Result<Outcome, QueryError> {
    let text = files
        .get(&flow.manuscript)
        .ok_or_else(|| {
            SlidesQueryError::Paginate {
                message: format!("flow {}: no file {}", flow.id, flow.manuscript),
            }
            .error()
        })?
        .clone();
    let paragraphs = paragraphs(&String::from_utf8_lossy(&text));
    let before = files.get(&flow.module).cloned();
    let context_of = |analyser: &Analyser, files: &Files| {
        analyser
            .tree()
            .map(|tree| context_key(tree, files, settings, flow, inputs.measure, inputs.version))
    };
    let module = |files: &Files| files.get(&flow.module).cloned();
    let mut planner = Planner::new(&flow.id, &paragraphs);
    if let Some((stored, proven)) = stored {
        planner.seed(stored, &paragraphs, proven);
    }
    let mut rounds = 0;
    let outcome = loop {
        let built = match planner.next() {
            Next::Converged => break Ended::Converged,
            Next::Stuck(unsettled) => break Ended::Stuck(unsettled),
            Next::Build(starts) => starts,
        };
        if rounds == settings.max_rounds {
            break Ended::RoundLimit;
        }
        rounds += 1;
        write_module(files, flow, &spans_of(&built, &paragraphs), changed);
        // Every page of a build setting each paragraph alone gives that paragraph's lines.
        let first = if built.len() == paragraphs.len() {
            0
        } else {
            planner.first_unmeasured(&built)
        };
        let keys: Vec<String> = (first + 1..=built.len())
            .map(|n| format!("{}-{n}", flow.id))
            .collect();
        let report = analyser.layout_of_slides(changed, files, ENTRY, inputs.fonts, &keys);
        *changed = Changed::Files(BTreeSet::new());
        let report = report?;
        let fits = page_fits(report.as_ref(), flow, first, built.len())?;
        planner.record(&built, first, &fits);
    };
    let pages = spans_of(&planner.plan(), &paragraphs);
    match outcome {
        Ended::Converged => {
            // The context is read with the converged pages in place, as a later run reads it
            // with them.
            write_module(files, flow, &pages, changed);
            analyser.layout_of_slides(changed, files, ENTRY, inputs.fonts, &[])?;
            *changed = Changed::Files(BTreeSet::new());
            let context = context_of(analyser, files).unwrap_or_default();
            Ok(Outcome {
                report: FlowReport {
                    id: flow.id.clone(),
                    module: flow.module.clone(),
                    status: FlowStatus::Converged,
                    rounds,
                    pages: pages.len(),
                    paragraphs: pages.iter().map(Vec::len).collect(),
                    key: plan_key(&context, &text),
                    unsettled: Vec::new(),
                },
                module: module(files),
                stored: Some(planner.stored(
                    context,
                    files_key(files, settings, flow, inputs.measure, inputs.version),
                    &pages,
                )),
            })
        }
        stuck => {
            let unsettled = match stuck {
                Ended::Stuck(unsettled) => unsettled,
                _ => planner.unsettled(),
            };
            match before {
                Some(bytes) => files.insert(flow.module.clone(), bytes),
                None => files.remove(&flow.module),
            };
            *changed = Changed::All;
            Ok(Outcome {
                report: FlowReport {
                    id: flow.id.clone(),
                    module: flow.module.clone(),
                    status: FlowStatus::Unconverged,
                    rounds,
                    pages: pages.len(),
                    paragraphs: pages.iter().map(Vec::len).collect(),
                    key: String::new(),
                    unsettled,
                },
                module: None,
                stored: None,
            })
        }
    }
}

fn write_module(files: &mut Files, flow: &Flow, pages: &[Vec<String>], changed: &mut Changed) {
    let bytes = pages_module(flow, pages).into_bytes();
    if files.get(&flow.module) != Some(&bytes) {
        files.insert(flow.module.clone(), bytes);
        if let Changed::Files(paths) = changed {
            paths.insert(flow.module.clone());
        }
    }
}

/// A text rectangle's width and height in EMU.
type Area = (i64, i64);

/// What the build measured of one page's text box.
#[derive(Debug, Clone, PartialEq)]
struct Fit {
    slide: String,
    /// The text rectangle's width and height in EMU: pages of one size hold the same lines.
    area: Area,
    lines: usize,
    capacity: usize,
    overflow_lines: usize,
    excerpt: String,
    /// The lines each of the page's paragraphs takes, as the box breaks it.
    paragraph_lines: Vec<usize>,
}

/// The measure of the flow's page boxes from page `first` (from 0) to page `pages` in the
/// layout report.
fn page_fits(
    report: Option<&LayoutReport>,
    flow: &Flow,
    first: usize,
    pages: usize,
) -> Result<Vec<Fit>, QueryError> {
    (first + 1..=pages)
        .map(|n| {
            let key = format!("{}-{n}", flow.id);
            let slide = report
                .and_then(|r| r.slides.iter().find(|s| s.key == key))
                .ok_or_else(|| {
                    SlidesQueryError::Paginate {
                    message: format!(
                        "flow {}: no slide {key}; the deck makes one slide per entry of `pages` \
                         from {}, keyed {}-1, {}-2, ...",
                        flow.id, flow.module, flow.id, flow.id
                    ),
                }.error()
                })?;
            let text = slide
                .elements
                .iter()
                .find(|e| e.key.as_deref() == Some(flow.element.as_str()))
                .and_then(|e| e.text.as_ref())
                .ok_or_else(|| {
                    SlidesQueryError::Paginate {
                        message: format!(
                            "flow {}: slide {key} has no text element keyed {}",
                            flow.id,
                            literal(&flow.element)
                        ),
                    }
                    .error()
                })?;
            // A box that grows to its text or shrinks the text never overflows, so every
            // paragraph would stay on the first page.
            if text.autofit != "none" {
                return Err(SlidesQueryError::Paginate {
                    message: format!(
                        "flow {}: element {} of slide {key} fits its text by {} autofit, so it \
                         never overflows; give it a fixed size (noAutofit)",
                        flow.id,
                        literal(&flow.element),
                        if text.autofit == "shrink" {
                            "normAutofit (shrink)"
                        } else {
                            "spAutoFit (resize)"
                        },
                    ),
                }
                .error());
            }
            Ok(Fit {
                slide: key,
                area: (text.rect.emu.cx, text.rect.emu.cy),
                lines: text.lines,
                capacity: text.capacity,
                overflow_lines: text.overflow_lines,
                excerpt: text.excerpt.clone(),
                paragraph_lines: text.paragraph_lines.clone(),
            })
        })
        .collect()
}

/// How a flow's rounds ended.
enum Ended {
    Converged,
    /// No break can settle these pages.
    Stuck(Vec<UnsettledPage>),
    /// The round limit came first; the plan's unsettled pages stand.
    RoundLimit,
}

/// What the planner asks for next.
#[derive(Debug, Clone, PartialEq)]
enum Next {
    /// Every page of the plan was measured to fit, and every page but the last was measured
    /// to overflow with the next paragraph added.
    Converged,
    /// No break can settle these pages.
    Stuck(Vec<UnsettledPage>),
    /// Build and measure these page breaks.
    Build(Vec<usize>),
}

/// The paragraphs of each page of the breaks `starts` (the first paragraph of each page).
fn spans_of(starts: &[usize], paragraphs: &[String]) -> Vec<Vec<String>> {
    (0..starts.len())
        .map(|i| {
            let end = starts.get(i + 1).copied().unwrap_or(paragraphs.len());
            paragraphs[starts[i]..end].to_vec()
        })
        .collect()
}

/// The page breaks, chosen from what the builds measured. The first build sets the whole
/// manuscript on one page, which gives the lines a page holds (a box's capacity is only known
/// where its text overflows it) and the lines each paragraph takes, since a paragraph breaks
/// into lines alone; where the box holds other paragraphs than the manuscript's, the second
/// build sets every paragraph on a page of its own for them. From then on the plan is the greedy one: each page takes
/// paragraphs while the span is measured, or else estimated from the paragraphs' own lines, to
/// fit. A plan whose pages are not all measured is built; a plan whose pages all fit is proven
/// full by building it with every other page given the next paragraph, the odd pages and the
/// even pages in turn. Each build measures at least one span not measured before, so the
/// rounds end.
struct Planner {
    /// The prefix of the page slides' keys.
    id: String,
    count: usize,
    /// The lines each paragraph takes on a page of its own, as measured or estimated; `None`
    /// before the first build.
    lines: Option<Vec<usize>>,
    /// The lines each paragraph was measured to take on a page of its own.
    measured_lines: Vec<Option<usize>>,
    /// The text rectangle of each page, by its place in the flow, as last measured.
    areas: Vec<Area>,
    /// The lines a text rectangle holds, measured where its text overflowed.
    capacity: HashMap<Area, usize>,
    /// What each built span `(area, start, end)` measured, keyed by the rectangle rather than
    /// the page so a page a trial emptied does not lose what the pages after it measured. It
    /// holds one entry per span a build set, at most the flow's pages per round, and is
    /// dropped with the flow.
    known: HashMap<(Area, usize, usize), Fit>,
    /// For each rectangle and first paragraph, the largest end measured to fit and the
    /// smallest measured to overflow: a span inside one that fits fits, and a span holding
    /// one that overflows overflows.
    bounds: HashMap<(Area, usize), (usize, usize)>,
    /// The paragraphs' openings, for a page no build measured.
    openings: Vec<String>,
}

impl Planner {
    fn new(id: &str, paragraphs: &[String]) -> Self {
        Self {
            id: id.to_string(),
            count: paragraphs.len(),
            lines: None,
            measured_lines: vec![None; paragraphs.len()],
            areas: Vec::new(),
            capacity: HashMap::new(),
            known: HashMap::new(),
            bounds: HashMap::new(),
            openings: paragraphs
                .iter()
                .map(|p| {
                    let mut opening: String = p.chars().take(40).collect();
                    if p.chars().count() > 40 {
                        opening.push('…');
                    }
                    opening
                })
                .collect(),
        }
    }

    fn end(&self, starts: &[usize], page: usize) -> usize {
        starts.get(page + 1).copied().unwrap_or(self.count)
    }

    /// The text rectangle page `page` has: as last measured there, or as the last page
    /// measured had it.
    fn area(&self, page: usize) -> Option<Area> {
        self.areas.get(page).or(self.areas.last()).copied()
    }

    /// What was measured of paragraphs `start..end` on page `page`.
    fn measured(&self, page: usize, start: usize, end: usize) -> Option<&Fit> {
        self.known.get(&(self.area(page)?, start, end))
    }

    /// Whether paragraphs `start..end` fit page `page`: as measured, or by the paragraphs' own
    /// lines against the page's capacity.
    fn fits(&self, page: usize, start: usize, end: usize) -> bool {
        if let Some(fit) = self.measured(page, start, end) {
            return fit.overflow_lines == 0;
        }
        if let Some(&(fits, overflows)) = self
            .area(page)
            .and_then(|area| self.bounds.get(&(area, start)))
        {
            if end <= fits {
                return true;
            }
            if end >= overflows {
                return false;
            }
        }
        let Some(lines) = &self.lines else {
            return false;
        };
        // A page never overflowed holds what the smallest overflowing page held.
        let capacity = self
            .area(page)
            .and_then(|a| self.capacity.get(&a))
            .or_else(|| self.capacity.values().min())
            .copied()
            .unwrap_or(usize::MAX);
        lines[start..end].iter().sum::<usize>() <= capacity
    }

    /// The greedy breaks over what is known.
    fn plan(&self) -> Vec<usize> {
        let mut starts = Vec::new();
        let mut start = 0;
        while start < self.count {
            let page = starts.len();
            starts.push(start);
            let mut end = start + 1;
            while end < self.count && self.fits(page, start, end + 1) {
                end += 1;
            }
            start = end;
        }
        starts
    }

    fn next(&self) -> Next {
        if self.count == 0 {
            return Next::Converged;
        }
        if self.known.is_empty() && self.capacity.is_empty() {
            return Next::Build(vec![0]);
        }
        // A manuscript the one page holds needs no paragraph measured alone.
        if self.lines.is_none() && !self.fits(0, 0, self.count) {
            return Next::Build((0..self.count).collect());
        }
        let plan = self.plan();
        let pages = plan.len();
        let spans: Vec<(usize, usize)> =
            (0..pages).map(|j| (plan[j], self.end(&plan, j))).collect();
        if spans.iter().enumerate().any(|(j, &(start, end))| {
            end - start == 1
                && self
                    .measured(j, start, end)
                    .is_some_and(|f| f.overflow_lines > 0)
        }) {
            return Next::Stuck(self.unsettled_of(&plan));
        }
        if spans
            .iter()
            .enumerate()
            .any(|(j, &(start, end))| self.measured(j, start, end).is_none())
        {
            return Next::Build(plan);
        }
        let untried: Vec<usize> = (0..pages.saturating_sub(1))
            .filter(|&j| self.measured(j, spans[j].0, spans[j].1 + 1).is_none())
            .collect();
        let Some(&first) = untried.first() else {
            return Next::Converged;
        };
        let mut trial = plan.clone();
        for &j in untried.iter().filter(|&&j| j % 2 == first % 2) {
            trial[j + 1] += 1;
        }
        // A page its trial emptied is gone.
        trial.dedup();
        trial.retain(|&s| s < self.count);
        Next::Build(trial)
    }

    /// The first page of the breaks `starts` whose span was not measured.
    fn first_unmeasured(&self, starts: &[usize]) -> usize {
        (0..starts.len())
            .find(|&j| self.measured(j, starts[j], self.end(starts, j)).is_none())
            .unwrap_or(0)
    }

    /// Records what `fits` measured of the pages of the breaks `built` from page `first`.
    fn record(&mut self, built: &[usize], first: usize, fits: &[Fit]) {
        if built.len() == self.count && first == 0 {
            self.lines = Some(fits.iter().map(|f| f.lines).collect());
            self.measured_lines = fits.iter().map(|f| Some(f.lines)).collect();
        } else if let ([0], [fit]) = (built, fits)
            && fit.paragraph_lines.len() == self.count
        {
            // A paragraph breaks into lines alone, so the whole manuscript on one page gives
            // the lines each takes on a page of its own.
            self.lines = Some(fit.paragraph_lines.clone());
            self.measured_lines = fit.paragraph_lines.iter().copied().map(Some).collect();
        }
        for (page, fit) in (first..).zip(fits) {
            if let Some(slot) = self.areas.get_mut(page) {
                *slot = fit.area;
            } else {
                self.areas.push(fit.area);
            }
            if fit.overflow_lines > 0 {
                self.capacity.insert(fit.area, fit.capacity);
            }
            self.know(fit.area, built[page], self.end(built, page), fit.clone());
        }
    }

    fn know(&mut self, area: Area, start: usize, end: usize, fit: Fit) {
        let bound = self
            .bounds
            .entry((area, start))
            .or_insert((start, usize::MAX));
        if fit.overflow_lines == 0 {
            bound.0 = bound.0.max(end);
        } else {
            bound.1 = bound.1.min(end);
        }
        self.known.insert((area, start, end), fit);
    }

    /// Starts from `stored`, the plan an earlier run converged to. Its boxes, capacities and
    /// paragraphs' lines become the estimates, a paragraph it did not measure estimated by its
    /// characters at the lines a character took in the paragraphs it measured. Where it was
    /// `proven` (measured in this run's context), the lines it measured stand as measured, and
    /// each of its pages that ends before the first paragraph that changed, the paragraph after
    /// it unchanged too, stands as measured to fit and to overflow with that paragraph added.
    fn seed(&mut self, stored: &StoredPlan, paragraphs: &[String], proven: bool) {
        self.areas.clone_from(&stored.areas);
        self.capacity = stored.capacity.iter().copied().collect();
        let old: Vec<&String> = stored.pages.iter().flatten().collect();
        let by_text: HashMap<&str, usize> = old
            .iter()
            .zip(&stored.lines)
            .filter_map(|(text, lines)| Some((text.as_str(), (*lines)?)))
            .collect();
        let known: Vec<Option<usize>> = paragraphs
            .iter()
            .map(|p| by_text.get(p.as_str()).copied())
            .collect();
        let (chars, lines) = paragraphs
            .iter()
            .zip(&known)
            .filter_map(|(p, l)| Some((p.chars().count(), (*l)?)))
            .fold((0, 0), |(c, l), (pc, pl)| (c + pc, l + pl));
        if lines > 0 {
            self.lines = Some(
                paragraphs
                    .iter()
                    .zip(&known)
                    .map(|(p, l)| {
                        l.unwrap_or_else(|| (p.chars().count() * lines).div_ceil(chars).max(1))
                    })
                    .collect(),
            );
        }
        if !proven {
            return;
        }
        self.measured_lines = known;
        let changed = old
            .iter()
            .zip(paragraphs)
            .position(|(a, b)| *a != b)
            .unwrap_or(old.len().min(paragraphs.len()));
        let mut start = 0;
        for (page, (text, &area)) in stored.pages.iter().zip(&stored.areas).enumerate() {
            let end = start + text.len();
            if end >= changed {
                break;
            }
            let fit = |overflow_lines| Fit {
                slide: format!("{}-{}", self.id, page + 1),
                area,
                lines: 0,
                capacity: 0,
                overflow_lines,
                excerpt: self.openings[start].clone(),
                paragraph_lines: Vec::new(),
            };
            let (fits, full) = (fit(0), fit(1));
            self.know(area, start, end, fits);
            self.know(area, start, end + 1, full);
            start = end;
        }
    }

    /// The plan to keep for `pages`, the converged pages, in `context`.
    fn stored(&self, context: String, files: String, pages: &[Vec<String>]) -> StoredPlan {
        let mut capacity: Vec<(Area, usize)> =
            self.capacity.iter().map(|(&a, &c)| (a, c)).collect();
        capacity.sort_unstable();
        StoredPlan {
            context,
            pages: pages.to_vec(),
            areas: self.areas.iter().take(pages.len()).copied().collect(),
            capacity,
            lines: self.measured_lines.clone(),
            files,
        }
    }

    /// The pages of the current plan not settled yet.
    fn unsettled(&self) -> Vec<UnsettledPage> {
        self.unsettled_of(&self.plan())
    }

    fn unsettled_of(&self, plan: &[usize]) -> Vec<UnsettledPage> {
        let pages = plan.len();
        (0..pages)
            .filter_map(|j| {
                let (start, end) = (plan[j], self.end(plan, j));
                let measured = self.measured(j, start, end);
                let (reason, overflow_lines) = match measured {
                    None => (Unsettled::Unmeasured, 0),
                    Some(f) if f.overflow_lines > 0 && end - start == 1 => {
                        (Unsettled::ParagraphTooLong, f.overflow_lines)
                    }
                    Some(f) if f.overflow_lines > 0 => (Unsettled::Overflow, f.overflow_lines),
                    Some(_) if j + 1 < pages && self.measured(j, start, end + 1).is_none() => {
                        (Unsettled::NotFull, 0)
                    }
                    Some(_) => return None,
                };
                Some(UnsettledPage {
                    page: j + 1,
                    slide: format!("{}-{}", self.id, j + 1),
                    reason,
                    overflow_lines,
                    excerpt: measured
                        .map_or_else(|| self.openings[start].clone(), |f| f.excerpt.clone()),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a page box of `capacity` lines and `width` characters a line measures of the
    /// breaks `starts`; `spacing` lines go between paragraphs, so a page's lines are more than
    /// the sum of its paragraphs' own and the estimate is wrong.
    fn measure(
        lengths: &[usize],
        starts: &[usize],
        capacity: usize,
        width: usize,
        spacing: usize,
    ) -> Vec<Fit> {
        (0..starts.len())
            .map(|i| {
                let end = starts.get(i + 1).copied().unwrap_or(lengths.len());
                let lines: usize = lengths[starts[i]..end]
                    .iter()
                    .map(|n| n.div_ceil(width))
                    .sum::<usize>()
                    + spacing * (end - starts[i] - 1);
                // As the layout report counts it: the lines that end within the box.
                Fit {
                    slide: format!("a-{}", i + 1),
                    area: (1, 1),
                    lines,
                    capacity: lines.min(capacity),
                    overflow_lines: lines.saturating_sub(capacity),
                    excerpt: String::new(),
                    paragraph_lines: lengths[starts[i]..end]
                        .iter()
                        .map(|n| n.div_ceil(width))
                        .collect(),
                }
            })
            .collect()
    }

    /// Greedy filling, the plan every converged run must equal.
    fn greedy(lengths: &[usize], capacity: usize, width: usize, spacing: usize) -> Vec<usize> {
        let mut starts = vec![0];
        let mut used = 0;
        for (i, n) in lengths.iter().enumerate() {
            let lines = n.div_ceil(width);
            let added = if used == 0 { lines } else { lines + spacing };
            if used + added > capacity && used > 0 {
                starts.push(i);
                used = lines;
            } else {
                used += added;
            }
        }
        starts
    }

    /// The planner run against [`measure`] for at most `rounds` builds.
    fn run(
        lengths: &[usize],
        capacity: usize,
        spacing: usize,
        rounds: usize,
    ) -> (Planner, Next, usize) {
        let planner = Planner::new("a", &texts(lengths));
        let (planner, next, rounds, _) = run_from(planner, lengths, capacity, spacing, rounds);
        (planner, next, rounds)
    }

    fn texts(lengths: &[usize]) -> Vec<String> {
        lengths.iter().map(|&n| "가".repeat(n)).collect()
    }

    /// [`run`] from `planner`, seeded or not, with the page boxes it measured.
    fn run_from(
        mut planner: Planner,
        lengths: &[usize],
        capacity: usize,
        spacing: usize,
        rounds: usize,
    ) -> (Planner, Next, usize, usize) {
        let mut boxes = 0;
        for round in 0..=rounds {
            let built = match planner.next() {
                Next::Build(starts) if round < rounds => starts,
                Next::Build(_) => break,
                done => return (planner, done, round, boxes),
            };
            let first = if built.len() == lengths.len() {
                0
            } else {
                planner.first_unmeasured(&built)
            };
            let fits = measure(lengths, &built, capacity, 40, spacing).split_off(first);
            boxes += fits.len();
            planner.record(&built, first, &fits);
        }
        let unsettled = planner.unsettled();
        (planner, Next::Stuck(unsettled), rounds, boxes)
    }

    fn appendix() -> Vec<usize> {
        (0..120).map(|i| 30 + (i * 37) % 170).collect()
    }

    #[test]
    fn a_long_appendix_converges_to_the_greedy_breaks_in_few_rounds() {
        let lengths = appendix();
        let (planner, next, rounds) = run(&lengths, 20, 0, 40);
        assert_eq!(next, Next::Converged);
        assert_eq!(planner.plan(), greedy(&lengths, 20, 40, 0));
        assert!(rounds <= 5, "{rounds} rounds");
    }

    #[test]
    fn an_estimate_the_measure_contradicts_still_converges_to_the_measured_breaks() {
        let lengths = appendix();
        let (planner, next, _) = run(&lengths, 20, 1, 60);
        assert_eq!(next, Next::Converged);
        assert_eq!(planner.plan(), greedy(&lengths, 20, 40, 1));
    }

    #[test]
    fn a_round_limit_leaves_pages_unsettled_and_names_them() {
        let (_, next, _) = run(&appendix(), 20, 1, 2);
        let Next::Stuck(unsettled) = next else {
            panic!("two rounds do not settle 120 paragraphs: {next:?}");
        };
        assert!(!unsettled.is_empty());
        assert!(unsettled.iter().all(|u| u.slide == format!("a-{}", u.page)));
    }

    #[test]
    fn a_paragraph_longer_than_a_page_stops_at_once() {
        let (_, next, _) = run(&[40, 2000, 40], 10, 0, 50);
        let Next::Stuck(unsettled) = next else {
            panic!("{next:?}");
        };
        assert!(
            unsettled
                .iter()
                .any(|u| u.reason == Unsettled::ParagraphTooLong)
        );
    }

    fn settings(id: &str, manuscript: &str, module: &str) -> PaginateFile {
        PaginateFile {
            flows: vec![Flow {
                id: id.into(),
                manuscript: manuscript.into(),
                module: module.into(),
                element: "flow".into(),
            }],
            max_rounds: 40,
        }
    }

    #[test]
    fn settings_naming_a_path_outside_the_deck_or_an_unsafe_id_are_refused() {
        assert!(check_settings(&settings("a", "text/a.md", "flow/a.tsx")).is_ok());
        for (id, manuscript, module) in [
            ("a", "text/a.md", "../outside.tsx"),
            ("a", "text/a.md", "/etc/a.tsx"),
            ("a", "text/a.md", "flow/../../a.tsx"),
            ("a", "text/a.md", "C:/a.tsx"),
            ("a", "text/a.md", "flow\\a.tsx"),
            ("a", "text/a.md", "flow//a.tsx"),
            ("a", "text/a.md", "flow/a.ts"),
            ("a", "../secret.md", "flow/a.tsx"),
            ("a", "/etc/passwd", "flow/a.tsx"),
            ("a", "flow/a.tsx", "flow/a.tsx"),
            ("../x", "text/a.md", "flow/a.tsx"),
            ("a/b", "text/a.md", "flow/a.tsx"),
            ("", "text/a.md", "flow/a.tsx"),
            ("a.json", "text/a.md", "flow/a.tsx"),
        ] {
            assert!(
                check_settings(&settings(id, manuscript, module)).is_err(),
                "{id} {manuscript} {module}"
            );
        }
        let mut twice = settings("a", "text/a.md", "flow/a.tsx");
        twice.flows.push(twice.flows[0].clone());
        assert!(check_settings(&twice).is_err());
    }

    #[test]
    fn the_module_header_keeps_the_manuscript_path_on_one_comment_line() {
        let flow = Flow {
            id: "a".into(),
            manuscript: "text/a.md\nexport const pwned = 1;\u{2028}x\u{2029}y\rz".into(),
            module: "flow/a.tsx".into(),
            element: "flow".into(),
        };
        let module = pages_module(&flow, &[vec!["one\u{2028}two".into()]]);
        let first = module.lines().next().expect("a header");
        assert!(first.starts_with("// "));
        assert!(
            !module.contains('\u{2028}') && !module.contains('\u{2029}') && !module.contains('\r')
        );
        assert_eq!(module.lines().filter(|l| l.contains("pwned")).count(), 1);
        assert!(first.contains("pwned"));
    }

    #[test]
    fn paragraphs_are_set_apart_by_blank_lines() {
        assert_eq!(
            paragraphs("첫 줄\n이어짐\n\n\n둘째\n  \n셋째\n"),
            ["첫 줄 이어짐", "둘째", "셋째"]
        );
    }

    /// The plan a converged run over `lengths` stores, and the page boxes it measured.
    fn stored_run(lengths: &[usize], spacing: usize) -> (StoredPlan, usize) {
        let planner = Planner::new("a", &texts(lengths));
        let (planner, next, _, boxes) = run_from(planner, lengths, 20, spacing, 60);
        assert_eq!(next, Next::Converged);
        let pages = spans_of(&planner.plan(), &texts(lengths));
        (
            planner.stored("context".into(), String::new(), &pages),
            boxes,
        )
    }

    #[test]
    fn a_resumed_run_keeps_the_pages_before_the_change_and_converges_to_the_fresh_plan() {
        for spacing in [0, 1] {
            let lengths = appendix();
            let (stored, _) = stored_run(&lengths, spacing);
            let mut edited = lengths.clone();
            edited[90] += 55;
            edited.insert(100, 64);
            let (_, fresh) = stored_run(&edited, spacing);
            let mut planner = Planner::new("a", &texts(&edited));
            planner.seed(&stored, &texts(&edited), true);
            // The pages ending before paragraph 90 stand measured.
            assert!(planner.measured(0, 0, stored.pages[0].len()).is_some());
            let (planner, next, _, boxes) = run_from(planner, &edited, 20, spacing, 60);
            assert_eq!(next, Next::Converged);
            assert_eq!(planner.plan(), greedy(&edited, 20, 40, spacing));
            assert!(
                boxes * 2 < fresh,
                "spacing {spacing}: resumed measuring {boxes} page boxes, fresh {fresh}"
            );
        }
    }

    #[test]
    fn a_plan_from_another_context_only_guides_and_every_page_is_measured_again() {
        let lengths = appendix();
        let (stored, _) = stored_run(&lengths, 0);
        // The same manuscript in a context where paragraphs are set farther apart.
        let mut planner = Planner::new("a", &texts(&lengths));
        planner.seed(&stored, &texts(&lengths), false);
        assert!(planner.known.is_empty());
        let (planner, next, _, _) = run_from(planner, &lengths, 20, 1, 60);
        assert_eq!(next, Next::Converged);
        assert_eq!(planner.plan(), greedy(&lengths, 20, 40, 1));
    }

    #[test]
    fn a_span_inside_one_measured_to_fit_fits_and_one_holding_an_overflow_overflows() {
        let mut planner = Planner::new("a", &texts(&[10, 10, 10, 10]));
        let fit = |overflow_lines| Fit {
            slide: "a-1".into(),
            area: (1, 1),
            lines: 0,
            capacity: 0,
            overflow_lines,
            excerpt: String::new(),
            paragraph_lines: Vec::new(),
        };
        planner.areas.push((1, 1));
        planner.know((1, 1), 0, 3, fit(0));
        planner.know((1, 1), 1, 3, fit(1));
        assert!(planner.fits(0, 0, 2));
        assert!(!planner.fits(0, 1, 4));
    }

    #[test]
    fn the_whole_manuscript_on_one_page_gives_each_paragraphs_lines_and_no_page_is_set_alone() {
        let lengths = appendix();
        let mut planner = Planner::new("a", &texts(&lengths));
        let mut builds = Vec::new();
        loop {
            let built = match planner.next() {
                Next::Build(starts) => starts,
                Next::Converged => break,
                Next::Stuck(unsettled) => panic!("{unsettled:?}"),
            };
            let first = planner.first_unmeasured(&built);
            let fits = measure(&lengths, &built, 20, 40, 1).split_off(first);
            planner.record(&built, first, &fits);
            builds.push(built.len());
        }
        assert!(
            builds.iter().all(|&pages| pages < lengths.len()),
            "{builds:?}"
        );
        assert_eq!(
            planner.measured_lines,
            lengths
                .iter()
                .map(|n| Some(n.div_ceil(40)))
                .collect::<Vec<_>>()
        );
        assert_eq!(planner.plan(), greedy(&lengths, 20, 40, 1));
    }
}
