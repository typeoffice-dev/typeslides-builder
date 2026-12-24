//! The scorer (`docs/design/agent-authoring.md`, 「작성 평가」, 지표): every metric computed
//! from a run's record by the same check, layout report and round trip `typeslides` runs, so a score is
//! a build result anyone can reproduce.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_lang::Edits;
use typecore_registry::{Child, Node};
use typeslides_doc::{
    Code, ContentSummary, DeckModel, ENTRY, Severity, build, import_pptx, write_pptx,
};
use typeslides_lang::run;
use typeslides_registry::Registry;
use typeslides_registry::meta::Tier as ComponentTier;

use crate::EvalError;
use crate::session::{Session, final_files};
use typeslides_registry::PRESENTATION_COMPONENTS;

/// What one model turn used, as the API's `usage` reports it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(default)]
    pub cache_creation_input_tokens: u64,
    #[serde(default)]
    pub cache_read_input_tokens: u64,
}

/// The mistakes that reached the output, by where they were found; the score is `total`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Mistakes {
    /// Error diagnostics of the last deck.
    pub errors: usize,
    /// Layout violations the deck's policy does not allow and the check reports as warnings:
    /// text overflowing its box, an element off the slide, texts overlapping.
    pub layout: usize,
    /// The deck built but its package could not be assembled.
    pub assembly: usize,
    /// The package did not come back as the same content: export, import, evaluate again,
    /// compare the content summaries.
    pub round_trip: usize,
    pub total: usize,
}

/// A run's metrics.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Score {
    pub mistakes: Mistakes,
    /// The share of edits kept without being refused; `None` for a run that made none.
    pub first_write_acceptance: Option<f64>,
    /// Refused edits before an edit to the same module was kept, by module.
    pub repairs: BTreeMap<String, usize>,
    /// The codes that refused edits and that the last deck reports, each with its count.
    pub codes: BTreeMap<String, usize>,
    /// Tokens the run read and wrote, summed over its turns; `None` without usage.
    pub context_tokens: Option<Usage>,
    /// `style-divergent` diagnostics of the last deck.
    pub style_divergent: usize,
    /// The share of the slides' shape-tree elements written with authoring-tier components;
    /// `None` for a deck with no element.
    pub library_share: Option<f64>,
}

/// The codes the check reports as layout violations.
const LAYOUT: &[Code] = &[
    Code::LayoutOverflow,
    Code::LayoutOffSlide,
    Code::LayoutOverlap,
    Code::LayoutItemsOverflow,
];

/// The modules a step's edits change.
fn edited_files(step: &crate::session::Step) -> Vec<String> {
    let mut files: Vec<String> = step.creates.clone();
    match &step.request.edits {
        Edits::Source(edits) => files.extend(edits.iter().map(|e| e.file.clone())),
        // The runner records element edits lowered to source edits; one recorded by hand as
        // element edits counts against no module of its own.
        Edits::Ast(_) => files.push("(element edits)".into()),
    }
    files.sort();
    files.dedup();
    files
}

/// The shape-tree elements of the slides of `root` and how many are authoring-tier components.
fn elements(registry: &Registry, root: &Node) -> (usize, usize) {
    fn slides<'n>(node: &'n Node, out: &mut Vec<&'n Node>) {
        if node.component == "Slide" {
            out.push(node);
            return;
        }
        for c in &node.children {
            if let Child::Node(n) = c {
                slides(n, out);
            }
        }
    }
    let mut found = Vec::new();
    slides(root, &mut found);
    let (mut all, mut authoring) = (0, 0);
    for slide in found {
        for c in &slide.children {
            let Child::Node(n) = c else { continue };
            let Some(meta) = registry.meta(&n.component) else {
                continue;
            };
            // A slide's notes, transition and animation are no element of its shape tree.
            if registry
                .accepted("Group")
                .is_some_and(|a| !a.components.contains(&n.component))
                && n.component != "Box"
            {
                continue;
            }
            all += 1;
            if meta.tier == ComponentTier::Authoring {
                authoring += 1;
            }
        }
    }
    (all, authoring)
}

/// Whether two builds hold the same content: slide order, paragraph, table, chart and
/// notes text (`ContentSummary`), the slides taken by position, since an imported deck keys
/// its slides by their place.
fn same_content(a: &Built, b: &Built) -> bool {
    let unkeyed = |built: &Built| {
        ContentSummary::of(&DeckModel::of(built).deck)
            .ok()
            .map(|mut summary| {
                for slide in &mut summary.slides {
                    slide.key.clear();
                }
                summary
            })
    };
    let a = unkeyed(a);
    a.is_some() && a == unkeyed(b)
}

/// Scores a recorded run: its last deck is its starting deck with its kept edits made.
pub fn score(
    session: &Session,
    usage: &[Usage],
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Score, EvalError> {
    let files = final_files(session, fonts)?;
    score_files(session, &files, usage, fonts)
}

/// Scores `files` as the last deck of `session`.
pub fn score_files(
    session: &Session,
    files: &Files,
    usage: &[Usage],
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Score, EvalError> {
    let last = run(files, ENTRY, fonts);
    let report = &last.report;
    let mut mistakes = Mistakes {
        errors: report.errors,
        layout: report
            .diagnostics
            .iter()
            .filter(|d| LAYOUT.contains(&d.code) && d.severity != Severity::Error)
            .count(),
        ..Mistakes::default()
    };
    if report.failure.is_some() {
        mistakes.errors += 1;
    }
    if let Some(built) = &last.built {
        match write_pptx(built) {
            Err(_) => mistakes.assembly = 1,
            Ok(exported) => {
                let back = import_pptx(&exported.bytes)
                    .map_err(|e| e.to_string())
                    .and_then(|imported| {
                        build(&imported.files, ENTRY, fonts).map_err(|e| e.to_string())
                    });
                let same = back.is_ok_and(|b| same_content(built, &b));
                if !same {
                    mistakes.round_trip = 1;
                }
            }
        }
    }
    mistakes.total = mistakes.errors + mistakes.layout + mistakes.assembly + mistakes.round_trip;

    let steps = &session.steps;
    let first_write_acceptance = (!steps.is_empty())
        .then(|| steps.iter().filter(|s| s.accepted).count() as f64 / steps.len() as f64);
    let mut repairs: BTreeMap<String, usize> = BTreeMap::new();
    let mut pending: BTreeMap<String, usize> = BTreeMap::new();
    let mut codes: BTreeMap<String, usize> = BTreeMap::new();
    for step in steps {
        let edited = edited_files(step);
        if step.accepted {
            for f in edited {
                let refused = pending.remove(&f).unwrap_or(0);
                *repairs.entry(f).or_insert(0) += refused;
            }
        } else {
            for f in edited {
                *pending.entry(f).or_insert(0) += 1;
            }
            for c in &step.refused_by {
                *codes.entry(c.clone()).or_insert(0) += 1;
            }
        }
    }
    // Refused edits never followed by a kept one still count against their module.
    for (f, n) in pending {
        *repairs.entry(f).or_insert(0) += n;
    }
    for d in &report.diagnostics {
        *codes.entry(d.code.as_str().to_string()).or_insert(0) += 1;
    }
    let context_tokens = (!usage.is_empty()).then(|| {
        usage.iter().fold(Usage::default(), |a, u| Usage {
            input_tokens: a.input_tokens + u.input_tokens,
            output_tokens: a.output_tokens + u.output_tokens,
            cache_creation_input_tokens: a.cache_creation_input_tokens
                + u.cache_creation_input_tokens,
            cache_read_input_tokens: a.cache_read_input_tokens + u.cache_read_input_tokens,
        })
    });
    let style_divergent = report
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::StyleDivergent)
        .count();
    let library_share = last.tree.as_ref().and_then(|tree| {
        let (all, authoring) = elements(&Registry::new(&PRESENTATION_COMPONENTS), tree);
        (all > 0).then(|| authoring as f64 / all as f64)
    });
    Ok(Score {
        mistakes,
        first_write_acceptance,
        repairs,
        codes,
        context_tokens,
        style_divergent,
        library_share,
    })
}
