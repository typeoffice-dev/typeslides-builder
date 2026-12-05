//! What a write-back touched for the edit itself: a signed package whose signature the edit
//! broke also loses its signature parts, with the root relationships and the content types that
//! name them, and the merge says so in its warnings.

use std::collections::BTreeSet;

use typeslides_pptx::Merge;

/// The parts `m` touched, the signature it dropped (and what names it) aside.
pub fn touched_by_edit(m: &Merge) -> BTreeSet<String> {
    without_signature(m.touched(), !m.warnings.is_empty())
}

/// `parts` without the signature parts, the root relationships and the content types when a
/// write dropped the signature (`dropped`).
pub fn without_signature(mut parts: BTreeSet<String>, dropped: bool) -> BTreeSet<String> {
    if dropped {
        parts.retain(|p| {
            !p.starts_with("_xmlsignatures/") && p != "_rels/.rels" && p != "[Content_Types].xml"
        });
    }
    parts
}
