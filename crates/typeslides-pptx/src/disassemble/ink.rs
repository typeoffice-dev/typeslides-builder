//! Ink content parts: InkML files the deck keeps. One related by the custom XML
//! relationship type is ink; one related by the `inkXml` type keeps that kind
//! (`RelKind::InkXml`), since PowerPoint draws it as nothing.

use super::{RawRel, Reading};
use crate::assemble::{content_type, rel};

impl Reading<'_> {
    /// Whether `r` relates an ink content part: a custom XML relationship whose target is
    /// InkML (MS-ODRAWXML 2.1.4).
    pub(super) fn is_ink(&self, r: &RawRel) -> bool {
        !r.external
            && r.kind == rel::CUSTOM_XML
            && self.content_type(&r.target).as_deref() == Some(content_type::INKML)
    }
}
