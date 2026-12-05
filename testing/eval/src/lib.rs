//! The authoring evaluation (`docs/design/agent-authoring.md`, 「작성 평가」 and 「기계 검사」).
//!
//! The score is the number of mistakes that reach the output, counted by the same check,
//! layout report and round trip `typeslides` runs, so a score is a build result anyone can reproduce.
//! What costs nothing runs in CI: the mistake corpus ([`mistakes`]), recorded sessions
//! replayed through `apply_edit` ([`session`]) and the scorer over a recorded run
//! ([`score`]) or a finished deck folder with its task's acceptance ([`accept`]). A run that
//! calls a model API ([`runner`]) is started by hand with a budget.

pub mod accept;
pub mod api;
pub mod mistakes;
pub mod runner;
pub mod score;
pub mod session;
pub mod tasks;

use std::fmt;
use std::path::{Path, PathBuf};

/// `testing/eval`, where the tasks, the corpus, the starting decks and the sessions lie.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Why an evaluation step could not be taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalError(pub String);

impl EvalError {
    pub fn new(message: impl Into<String>) -> Self {
        EvalError(message.into())
    }
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EvalError {}
