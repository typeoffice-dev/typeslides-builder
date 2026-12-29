//! Ink content parts: InkML files the deck keeps. One related by the custom XML
//! relationship type is ink; one related by the `inkXml` type keeps that kind
//! (`RelKind::InkXml`), since PowerPoint draws it as nothing.

use super::RawRel;
use super::types::PartTypes;
use crate::assemble::{content_type, rel};

/// Whether `r` relates an ink content part: a custom XML relationship whose target is InkML
/// (MS-ODRAWXML 2.1.4). `types` are the content types of the package's parts.
pub(super) fn is_ink(types: &PartTypes<'_>, r: &RawRel) -> bool {
    !r.external && r.kind == rel::CUSTOM_XML && types.of(&r.target) == Some(content_type::INKML)
}
