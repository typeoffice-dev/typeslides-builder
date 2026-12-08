//! Recorded sessions and their replay (`docs/design/agent-authoring.md`, 「기계 검사」, 재생 and
//! 증분과 전체): an evaluation run's edits in the order the agent made them, each with whether
//! `apply_edit` kept it. A session replays through a live deck ([`LiveDeck`]), as edit mode
//! applies edits: each edit is checked by one incremental build of the files it changes. The
//! replay must give the same sequence of kept and refused edits and end on a deck with no error
//! and no diagnostic the starting deck did not have, so a registry change that lets a known
//! mistake through fails without calling a model; and each edit must come to the outcome the
//! same edit checked by full rebuilds comes to. Each edited state is also built incrementally
//! and in full, and the two must agree.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use typeslides_lang::SLIDES_LANG;

use serde::{Deserialize, Serialize};
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_doc::Work;
use typecore_font::AppFonts;
use typecore_lang::Edits;
use typecore_lang::Wants;
use typecore_lang::ast::lower;
use typeslides_doc::{Code, Diagnostic, ENTRY, Severity, SlidesMemo, SlidesWork, SourceEdit};
use typeslides_lang::{Analyser, EditRequest, LiveDeck, analyse, apply_edit, run};

use crate::EvalError;
use crate::mistakes::starting_deck;

/// The folder the committed sessions lie in.
pub fn sessions_dir() -> PathBuf {
    crate::root().join("sessions")
}

/// What a recorded run was: the task, the condition, the model and the skill commit it ran
/// with. A seed session written by hand has none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunInfo {
    pub task: String,
    pub condition: String,
    pub model: String,
    /// The commit of the authoring skill the run gave the agent (condition `A+S`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_commit: Option<String>,
    /// The builder commit the run built with.
    pub builder_commit: String,
}

/// One edit of a session and whether `apply_edit` kept it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// Files the step adds, empty, before its edits are applied: a new module the edits
    /// write. A refused step leaves them out with its edits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub creates: Vec<String>,
    pub request: EditRequest,
    pub accepted: bool,
    /// The codes that refused a refused edit, each once, sorted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused_by: Vec<String>,
    /// What the step is, for a reader of a seed session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A recorded session over one starting deck.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    /// The starting deck ([`starting_deck`]).
    pub deck: String,
    /// Files the run added to the starting deck before its first edit, by deck path.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<RunInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub steps: Vec<Step>,
}

impl Session {
    /// The files the session starts from.
    pub fn start(&self) -> Result<Files, EvalError> {
        let mut files = starting_deck(&self.deck)?;
        for (path, text) in &self.files {
            files.insert(path.clone(), text.clone().into_bytes());
        }
        Ok(files)
    }
}

/// Reads a session file.
pub fn read_session(path: &Path) -> Result<Session, EvalError> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| EvalError::new(format!("{}: {e}", path.display())))?;
    serde_json::from_str(&text).map_err(|e| EvalError::new(format!("{}: {e}", path.display())))
}

/// Every committed session, by file name, sorted.
pub fn sessions() -> Result<Vec<(String, Session)>, EvalError> {
    let dir = sessions_dir();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| EvalError::new(format!("{}: {e}", dir.display())))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| {
            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            read_session(p).map(|s| (name, s))
        })
        .collect()
}

/// Where a replay departed from its record.
#[derive(Debug, Clone, PartialEq)]
pub enum Departure {
    /// Step `step` (from 0) was kept where the record refused it, or the other way round;
    /// `refused_by` are the codes that refused it in the replay.
    Verdict {
        step: usize,
        recorded: bool,
        replayed: bool,
        refused_by: Vec<Code>,
    },
    /// The request could not be applied at all.
    Request { step: usize, reason: String },
    /// The live deck's incremental edit came to another outcome, or other files, than the
    /// same edit checked by full rebuilds.
    Incremental { step: usize },
    /// The last deck has errors, or diagnostics the starting deck did not have.
    Final { left: Vec<Diagnostic> },
}

/// The diagnostics of `after` beyond what `before` had, counted per code and severity.
fn beyond(before: &[Arc<Diagnostic>], after: &[Arc<Diagnostic>]) -> Vec<Diagnostic> {
    let mut had: BTreeMap<(Code, Severity), usize> = BTreeMap::new();
    for d in before {
        *had.entry((d.code, d.severity)).or_insert(0) += 1;
    }
    after
        .iter()
        .filter(|d| match had.get_mut(&(d.code, d.severity)) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        })
        .map(|d| Diagnostic::clone(d))
        .collect()
}

/// The codes of `refused_by`, each once, sorted by their text.
pub fn refusing_codes(refused_by: &[Diagnostic]) -> Vec<Code> {
    let mut codes: Vec<Code> = refused_by.iter().map(|d| d.code).collect();
    codes.sort_by_key(|c| c.as_str());
    codes.dedup();
    codes
}

/// Replays `session` through `apply_edit`, measuring in `fonts`. Returns every departure
/// from the record; none means the replay matches.
pub fn replay(
    session: &Session,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Vec<Departure>, EvalError> {
    if session.run.as_ref().is_some_and(|r| r.condition == "B") {
        return Err(EvalError::new(
            "a condition B session writes files unchecked: it has no verdicts to replay",
        ));
    }
    let start = session.start()?;
    let first = analyse(&start, ENTRY, fonts, Wants::default()).run.report;
    let mut live = LiveDeck::new(start, ENTRY, fonts);
    let mut out = Vec::new();
    for (i, step) in session.steps.iter().enumerate() {
        // The full rebuild the live deck's incremental one must equal.
        let before = with_created(live.files(), step);
        let full = apply_edit(&before, ENTRY, fonts, &step.request, None);
        let outcome = match live.apply_edit(&step.creates, &step.request, None) {
            Ok(outcome) => outcome,
            Err(e) => {
                out.push(Departure::Request {
                    step: i,
                    reason: format!("{e:?}"),
                });
                continue;
            }
        };
        match &full {
            Ok((f, kept))
                if f.accepted == outcome.accepted
                    && f.refused_by == outcome.refused_by
                    && f.check == outcome.check
                    && kept.as_ref().is_none_or(|k| k == live.files()) => {}
            _ => out.push(Departure::Incremental { step: i }),
        }
        let refused_by = refusing_codes(&outcome.refused_by);
        let recorded: Vec<&str> = step.refused_by.iter().map(String::as_str).collect();
        let replayed: Vec<&str> = refused_by.iter().map(|c| c.as_str()).collect();
        if outcome.accepted != step.accepted || recorded != replayed {
            out.push(Departure::Verdict {
                step: i,
                recorded: step.accepted,
                replayed: outcome.accepted,
                refused_by,
            });
        }
    }
    let last = analyse(live.files(), ENTRY, fonts, Wants::default())
        .run
        .report;
    let mut left: Vec<Diagnostic> = beyond(&first.diagnostics, &last.diagnostics);
    for d in last
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
    {
        if !left.contains(&**d) {
            left.push(Diagnostic::clone(d));
        }
    }
    if !left.is_empty() {
        out.push(Departure::Final { left });
    }
    Ok(out)
}

/// The work the incremental build does as `session` replays through a live deck: the counters
/// after the deck's first build, then after each step, with those of the presentation's own
/// step. What one edit rebuilt and what it took from the build before is the difference of two
/// neighbours.
pub fn replay_work(
    session: &Session,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Vec<(Work, SlidesWork)>, EvalError> {
    let counts = |live: &LiveDeck| -> Result<(Work, SlidesWork), EvalError> {
        let slides = live
            .part_memo::<SlidesMemo>()
            .ok_or_else(|| EvalError::new("the live deck keeps no presentation step"))?;
        Ok((live.work(), slides.work()))
    };
    let mut live = LiveDeck::new(session.start()?, ENTRY, fonts);
    let mut counted = vec![counts(&live)?];
    for (i, step) in session.steps.iter().enumerate() {
        live.apply_edit(&step.creates, &step.request, None)
            .map_err(|e| EvalError::new(format!("step {i}: {e:?}")))?;
        counted.push(counts(&live)?);
    }
    Ok(counted)
}

/// Where an incremental build of a state differed from a full one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divergence {
    /// The step (from 0) whose edited state was built, and whether it was the attempted
    /// state or the state kept after it.
    pub step: usize,
    pub kept: bool,
    /// What differed: `model`, `layout report` or `diagnostics`.
    pub what: &'static str,
}

/// How the files that differ between two consecutive states are named to the analyser:
/// given the files before and after, the [`Changed`] it is told.
pub type Told<'t> = &'t dyn Fn(&Files, &Files) -> Changed;

/// The files that differ between `held` and `next`, named truthfully.
pub fn truthfully(held: &Files, next: &Files) -> Changed {
    Changed::Files(
        held.keys()
            .chain(next.keys())
            .filter(|p| held.get(*p) != next.get(*p))
            .cloned()
            .collect::<BTreeSet<String>>(),
    )
}

/// The analysis wanted of every state compared.
const WANTS: Wants = Wants {
    layout: true,
    context: false,
};

/// Builds `next` with `analyser`, told by `told` what changed since `held`, and in full, and
/// returns what differs.
fn compare_states(
    analyser: &mut Analyser,
    held: &Files,
    next: &Files,
    told: Told<'_>,
    fonts: Option<&Arc<AppFonts>>,
) -> Vec<&'static str> {
    let incremental = analyser.analyse(&told(held, next), next, ENTRY, fonts, WANTS);
    let full = analyse(next, ENTRY, fonts, WANTS);
    let mut what = Vec::new();
    if incremental.run.built != full.run.built {
        what.push("model");
    }
    if incremental.layout != full.layout {
        what.push("layout report");
    }
    if incremental.run.report != full.run.report {
        what.push("diagnostics");
    }
    what
}

/// Builds every state `session` passes through, the edited files of each step and the files
/// kept after it, both incrementally (one [`Analyser`] across the session, told which files
/// changed) and in full, and returns where they differ.
pub fn incremental_against_full(
    session: &Session,
    fonts: Option<&Arc<AppFonts>>,
) -> Result<Vec<Divergence>, EvalError> {
    incremental_against_full_told(session, fonts, &truthfully)
}

/// [`incremental_against_full`] with the analyser told by `told` which files changed. A
/// telling that leaves a changed file out stands for a memo that reuses what it must rebuild.
pub fn incremental_against_full_told(
    session: &Session,
    fonts: Option<&Arc<AppFonts>>,
    told: Told<'_>,
) -> Result<Vec<Divergence>, EvalError> {
    let mut files = session.start()?;
    let mut analyser = Analyser::default();
    analyser.analyse(&Changed::All, &files, ENTRY, fonts, WANTS);
    let mut out = Vec::new();
    for (i, step) in session.steps.iter().enumerate() {
        let before = with_created(&files, step);
        let (_, kept) = apply_edit(&before, ENTRY, fonts, &step.request, None)
            .map_err(|e| EvalError::new(format!("step {i}: {e:?}")))?;
        let attempted = attempted_files(&before, &step.request)?;
        let next = kept.unwrap_or_else(|| files.clone());
        for (held, state, was_kept) in [(&files, &attempted, false), (&attempted, &next, true)] {
            for what in compare_states(&mut analyser, held, state, told, fonts) {
                out.push(Divergence {
                    step: i,
                    kept: was_kept,
                    what,
                });
            }
        }
        files = next;
    }
    Ok(out)
}

/// Builds each of `states` after the first incrementally, with one [`Analyser`] told by
/// `told` what changed since the state before, and in full; returns, for each state where
/// they differ, its index (from 1) and what differed. For states that no edit of a session
/// reaches, such as a picture replaced by another.
pub fn states_incremental_against_full(
    states: &[Files],
    fonts: Option<&Arc<AppFonts>>,
    told: Told<'_>,
) -> Vec<(usize, &'static str)> {
    let Some(first) = states.first() else {
        return Vec::new();
    };
    let mut analyser = Analyser::default();
    analyser.analyse(&Changed::All, first, ENTRY, fonts, WANTS);
    let mut out = Vec::new();
    for (i, pair) in states.windows(2).enumerate() {
        for what in compare_states(&mut analyser, &pair[0], &pair[1], told, fonts) {
            out.push((i + 1, what));
        }
    }
    out
}

/// `files` with the files `step` creates added, empty.
fn with_created(files: &Files, step: &Step) -> Files {
    let mut out = files.clone();
    for path in &step.creates {
        out.entry(path.clone()).or_default();
    }
    out
}

/// The files a session ends on: each kept step's edits made in order. A session whose edits
/// were not checked when they were made (condition `B`, which writes files directly) has
/// every step made; any other keeps the steps the live deck's `apply_edit` keeps, replayed.
pub fn final_files(session: &Session, fonts: Option<&Arc<AppFonts>>) -> Result<Files, EvalError> {
    let start = session.start()?;
    if session.run.as_ref().is_some_and(|r| r.condition == "B") {
        let mut files = start;
        for step in &session.steps {
            files = attempted_files(&with_created(&files, step), &step.request)?;
        }
        return Ok(files);
    }
    let mut live = LiveDeck::new(start, ENTRY, fonts);
    for (i, step) in session.steps.iter().enumerate() {
        live.apply_edit(&step.creates, &step.request, None)
            .map_err(|e| EvalError::new(format!("step {i}: {e:?}")))?;
    }
    Ok(live.files().clone())
}

/// `files` with the edits of `request` made, kept or not: element edits are lowered to source
/// edits against the evaluated tree first, as `apply_edit` lowers them.
pub fn attempted_files(files: &Files, request: &EditRequest) -> Result<Files, EvalError> {
    let edits = match &request.edits {
        Edits::Source(edits) => edits.clone(),
        Edits::Ast(edits) => {
            let tree = run(files, ENTRY, None).tree;
            lower(&SLIDES_LANG, files, tree.as_ref(), edits)
                .map_err(|e| EvalError::new(format!("{e:?}")))?
        }
    };
    let mut by_file: BTreeMap<&str, Vec<&SourceEdit>> = BTreeMap::new();
    for e in &edits {
        by_file.entry(e.file.as_str()).or_default().push(e);
    }
    let mut out = files.clone();
    for (file, mut edits) in by_file {
        // An edit that creates a file holds all of its text.
        if let [only] = edits.as_slice()
            && only.create
        {
            out.insert(file.to_string(), only.text.clone().into_bytes());
            continue;
        }
        let text = files
            .get(file)
            .and_then(|b| std::str::from_utf8(b).ok())
            .ok_or_else(|| EvalError::new(format!("{file}: not a UTF-8 file of the deck")))?;
        let at = |line, column| {
            offset(text, line, column)
                .ok_or_else(|| EvalError::new(format!("{file}:{line}:{column} is not in the file")))
        };
        // The last range first, so every offset still holds when its edit is made.
        edits.sort_by_key(|e| std::cmp::Reverse((e.line, e.column)));
        let mut edited = text.to_string();
        for e in edits {
            let (start, end) = (at(e.line, e.column)?, at(e.end_line, e.end_column)?);
            edited.replace_range(start..end, &e.text);
        }
        out.insert(file.to_string(), edited.into_bytes());
    }
    Ok(out)
}

/// The byte offset of `line:column` (from 1, the column in UTF-16 code units) in `text`.
fn offset(text: &str, line: u32, column: u32) -> Option<usize> {
    let start: usize = text
        .split_inclusive('\n')
        .take(usize::try_from(line).ok()?.checked_sub(1)?)
        .map(str::len)
        .sum();
    let rest = text.get(start..)?;
    let end_of_line = rest.find('\n').unwrap_or(rest.len());
    let mut units = 1;
    for (i, c) in rest[..end_of_line].char_indices() {
        if units == column {
            return Some(start + i);
        }
        units += u32::try_from(c.len_utf16()).ok()?;
    }
    (units == column).then_some(start + end_of_line)
}
