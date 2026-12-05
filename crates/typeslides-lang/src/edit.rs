//! `apply_edit` and `typeslides edit`: edits applied to a copy of the deck's files, which are kept
//! only when the rebuilt deck has no mistake the deck did not have before and changes only
//! what the request expects (`docs/design/agent-authoring.md`, 「편집 검사」). The deck's request
//! and outcome over the shared edit engine (`typecore_lang::apply_edit`).

use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use typecore_doc::Difference;
use typecore_doc::Files;
use typecore_doc::PartMemo;
use typecore_doc::Work;
use typecore_font::AppFonts;
use typeslides_doc::{ContentSummary, Diagnostic, SourceEdit};
// The shared engine's outcome and edit are named as the deck's own are.
use typecore_lang::{CheckReport, Edits, FixResult, LiveDocument, QueryError, Run};
use typecore_lang::{EditOutcome as CoreEditOutcome, apply_edit as core_apply_edit};

use crate::ast::SLIDES_LANG;
use crate::diff::DiffReport;
use crate::expect::{Expect, unexpected};
use crate::slides_check::typed;

/// What `apply_edit` takes: the edits, every range against the files as they are now, and
/// what they must leave as it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EditRequest {
    pub edits: Edits,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<Expect>,
}

impl EditRequest {
    /// A request of source edits with no expectation.
    pub fn source(edits: Vec<SourceEdit>) -> Self {
        EditRequest {
            edits: Edits::Source(edits),
            expect: None,
        }
    }
}

/// What an edit came to.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct EditOutcome {
    /// Whether the edits were kept.
    pub accepted: bool,
    /// The files the edits change, by deck path, with the safe fixes applied after them.
    pub changed: Vec<String>,
    /// The diagnostics the edits brought in that refuse them: an error the deck did not
    /// have, or a text overflow measured in the deck's faces, in a module checked as
    /// authored, that it did not have. Edits that stop the deck for a reason with no code
    /// are refused with none here and that reason in `check.failure`.
    pub refused_by: Vec<Diagnostic>,
    /// Where the edited deck differs from what `expect` keeps; any refuses the edits.
    pub unexpected: Vec<Difference>,
    /// The safe fixes of the diagnostics the edits opened, judged, and applied where they
    /// passed.
    pub fixes: Vec<FixResult>,
    /// What the kept edits changed against the deck before them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<DiffReport>,
    /// The check of the edited deck.
    pub check: CheckReport,
}

impl From<CoreEditOutcome> for EditOutcome {
    fn from(outcome: CoreEditOutcome) -> Self {
        EditOutcome {
            accepted: outcome.accepted,
            changed: outcome.changed,
            refused_by: outcome.refused_by,
            unexpected: outcome.unexpected,
            fixes: outcome.fixes,
            diff: typed(outcome.diff),
            check: outcome.check,
        }
    }
}

/// Where the deck of `after` differs from what `request.expect` keeps of the deck of
/// `before`, `content` the summary of the PPTX `expect.content` names.
fn kept(
    request: &EditRequest,
    content: Option<&ContentSummary>,
    before: &Run,
    after: &Run,
) -> Result<Vec<Difference>, QueryError> {
    match &request.expect {
        Some(expect) => unexpected(expect, content, before, after),
        None => Ok(Vec::new()),
    }
}

/// Applies the edits of `request` to a copy of `files`, checks the deck it makes and keeps
/// it unless the edits bring in a refusing diagnostic ([`refusing`](typecore_lang::refusing))
/// or change what `request.expect` keeps. A mistake the deck already had does not refuse an
/// edit, so a deck read from a PPTX can be edited. `content` is the summary of the PPTX
/// `expect.content` names ([`ContentCache`](crate::ContentCache)). When the edits are kept,
/// the safe fixes of the diagnostics they opened are judged and those that pass applied with
/// them, and the outcome carries the diff report. Returns the outcome and, when the edits are
/// kept, the edited files.
pub fn apply_edit(
    files: &Files,
    entry: &str,
    fonts: Option<&Arc<AppFonts>>,
    request: &EditRequest,
    content: Option<&ContentSummary>,
) -> Result<(EditOutcome, Option<Files>), QueryError> {
    let keep = |before: &Run, after: &Run| kept(request, content, before, after);
    core_apply_edit(&SLIDES_LANG, files, entry, fonts, &request.edits, &keep)
        .map(|(outcome, kept)| (outcome.into(), kept))
}

/// A deck edited live, as edit mode edits one: every edit is checked by the incremental
/// build, told the files the edit changes, never by a full rebuild. The deck before an edit
/// is the run kept from the last one, so an edit runs one incremental build of the edited
/// files, and one more when safe fixes are applied; the memo reuses every slide and part the
/// changed files do not reach. A refused edit leaves the memo at the edited files, so the
/// next build is told the refused edit's files changed back.
pub struct LiveDeck(LiveDocument);

impl LiveDeck {
    /// The deck `files` with its entry module, built once in full.
    pub fn new(files: Files, entry: &str, fonts: Option<&Arc<AppFonts>>) -> LiveDeck {
        LiveDeck(LiveDocument::new(&SLIDES_LANG, files, entry, fonts))
    }

    /// The files the deck holds.
    pub fn files(&self) -> &Files {
        self.0.files()
    }

    /// The run of the files the deck holds.
    pub fn run(&mut self) -> Run {
        self.0.run()
    }

    /// The work the incremental build has done.
    pub fn work(&self) -> Work {
        self.0.work()
    }

    /// What the product's step of the incremental build keeps, read as its own type `T`.
    pub fn part_memo<T: PartMemo>(&self) -> Option<&T> {
        self.0.part_memo()
    }

    /// [`apply_edit`] on the live deck: the same outcome, every run incremental. `creates`
    /// names files the edits write that the deck does not hold yet (a new slide module): they
    /// are added empty before the edits and dropped again when the edits are refused. Kept
    /// edits become the deck's files.
    pub fn apply_edit(
        &mut self,
        creates: &[String],
        request: &EditRequest,
        content: Option<&ContentSummary>,
    ) -> Result<EditOutcome, QueryError> {
        let keep = |before: &Run, after: &Run| kept(request, content, before, after);
        self.0
            .apply_edit(creates, &request.edits, &keep)
            .map(Into::into)
    }
}
