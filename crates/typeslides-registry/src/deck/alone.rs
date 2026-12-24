//! What a slide writes on its own: how a rewrite that changes a slide's shapes, its timing and
//! its own props together is proved (`docs/design/import-restructuring.md`, R15).

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_model::relationship::Relationship;
use typecore_ooxml::write_fragment;
use typecore_registry::diagnostic::Diagnostic;
use typecore_registry::node::Node;
use typecore_registry::write::Writer;
use typeslides_model::schema::p;

use super::Builder;
use crate::Registry;
use crate::tags;

/// The slots of a slide whose children its own part holds; its notes and its comments are parts of
/// their own.
const OWN_SLOTS: &[&str] = &["fields", "shapes", "timing", "narration", "sounds"];

/// A slide as it is written on its own.
#[derive(Debug, Clone, PartialEq)]
pub struct SlideAlone {
    /// The slide's part.
    pub xml: String,
    /// The relationships of the part.
    pub rels: Vec<Relationship>,
    /// The tag lists the slide writes, each by the index its relationship names.
    pub tags: Vec<p::TagList>,
}

impl Registry {
    /// What `slide`, a slide of a presentation whose slides are `size` (EMU) and that states
    /// `language` for text that states none, writes on its own: its library calls expanded, its
    /// narration and its sounds lowered. An element the deck builder lifts into a part of its own
    /// (a chart, a diagram) stands in it as an empty graphic frame of its key. `preserved` holds
    /// the deck's preserved files by deck path.
    ///
    /// # Errors
    ///
    /// What the slide's own part cannot be written for.
    pub fn slide_alone(
        &self,
        slide: &Node,
        size: (i64, i64),
        language: Option<&str>,
        preserved: &BTreeMap<String, String>,
    ) -> Result<SlideAlone, Vec<Diagnostic>> {
        let mut own = slide.clone();
        own.children = slide
            .children
            .iter()
            .filter(|child| {
                self.slot_for(&slide.component, child)
                    .is_some_and(|slot| OWN_SLOTS.contains(&slot.name))
            })
            .map(|child| self.stub_lifted(child, None))
            .collect();
        let (own, findings) = self.expand_tree(&own);
        if !findings.is_empty() {
            return Err(findings);
        }
        let mut writer = Writer::new(self, self);
        writer.preserved = Arc::new(preserved.clone());
        let mut builder = Builder::new(self, writer, size, language.map(str::to_owned));
        let (written, _) = builder.slide(&own, 0);
        if !builder.writer.findings.is_empty() {
            return Err(builder.writer.findings);
        }
        Ok(SlideAlone {
            xml: write_fragment(&written.slide, "p:sld"),
            rels: written.rels,
            tags: tags::parts(&builder.writer)
                .map(|parts| parts.tags.clone())
                .unwrap_or_default(),
        })
    }
}
