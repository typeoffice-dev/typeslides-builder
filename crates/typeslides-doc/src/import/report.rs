//! The import report (`docs/design/import-restructuring.md`, 「실행 위치」): for each rewrite,
//! how many elements it applied to, how many stayed in the literal form and why, and what
//! the normalisations and the deck-wide verdict did.

use std::collections::BTreeMap;
use std::fmt;

use typeslides_registry::restructure::Rewrite;

use super::{ImportMetrics, ImportPlaces};

/// One rewrite's count.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RewriteCount {
    /// The elements the rewrite applied to.
    pub applied: usize,
    /// The elements a candidate was found for that stayed in their earlier form.
    pub kept: usize,
    /// Why they stayed, with how many stayed for each reason.
    pub reasons: BTreeMap<String, usize>,
}

impl RewriteCount {
    pub(super) fn keep(&mut self, reason: &str) {
        self.kept += 1;
        *self.reasons.entry(reason.to_string()).or_default() += 1;
    }
}

/// What a restructured import did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Each rewrite's count, by the design's name for it (`R2`) or a normalisation's flag.
    pub rewrites: BTreeMap<String, RewriteCount>,
    /// The library calls left in the literal form because their residue passed the
    /// threshold.
    pub over_threshold: usize,
    /// What the deck-wide verdict sent back to the literal form, one line each: the
    /// element or part and the difference that sent it back.
    pub reverted: Vec<String>,
    /// The modules written without the import marker: every element in them restructured
    /// without residue.
    pub unmarked: Vec<String>,
    /// The stop criteria's metrics of the slides written.
    pub metrics: ImportMetrics,
    /// Where the elements the metrics count stand, and the ones kept as the package wrote them.
    pub places: ImportPlaces,
    /// How many times the import built the whole deck to prove a form: the literal deck, the
    /// restructured one, the `Box`es' candidates and the printed deck with its marks. Each
    /// is one pass over the deck, so the proofs cost this many passes however many elements
    /// a rewrite changes.
    pub builds: usize,
}

impl ImportReport {
    pub(super) fn count(&mut self, rewrite: Rewrite) -> &mut RewriteCount {
        self.rewrites.entry(rewrite.code().to_string()).or_default()
    }
}

impl fmt::Display for ImportReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (code, count) in &self.rewrites {
            write!(f, "{code}: {} applied, {} kept", count.applied, count.kept)?;
            if !count.reasons.is_empty() {
                let reasons: Vec<String> = count
                    .reasons
                    .iter()
                    .map(|(r, n)| format!("{n} {r}"))
                    .collect();
                write!(f, " ({})", reasons.join(", "))?;
            }
            writeln!(f)?;
        }
        if self.over_threshold > 0 {
            writeln!(
                f,
                "{} library call(s) kept literal: residue over the threshold",
                self.over_threshold
            )?;
        }
        for line in &self.reverted {
            writeln!(f, "reverted: {line}")?;
        }
        writeln!(
            f,
            "{} module(s) written without the import marker",
            self.unmarked.len()
        )
    }
}
