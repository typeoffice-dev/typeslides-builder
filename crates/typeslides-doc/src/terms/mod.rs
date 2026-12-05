//! The deck glossary (`docs/design/deck-inputs.md`, 「덱 용어집」): where the file is among a
//! deck's files, and the diagnostics a built deck gets against it. The file's reading and the
//! check of the translations are typecore-doc's.

mod review;
mod texts;

pub use review::TermReview;

/// Where the glossary file is among a deck's files.
pub const GLOSSARY: &str = ".typeslides/glossary.json";
