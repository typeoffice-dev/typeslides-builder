//! A presentation's answers to its text bodies: the relationships of the part each stage was
//! stated in, and the deck's files.

use std::sync::Arc;

use typecore_model::relationship::Relationship;
use typecore_model::resolve::Source;
use typecore_text::applied::TextSources;
use typeslides_model::resolve::Scope;

/// The text sources of a slide, layout or master scope.
pub(super) struct DeckText<'s, 'a>(pub &'s Scope<'a>);

impl<'a> TextSources<'a> for DeckText<'_, 'a> {
    fn rels(&self, source: Source<'a>) -> &'a [Relationship] {
        self.0.rels(source)
    }

    fn file(&self, path: &str) -> Option<Arc<[u8]>> {
        self.0.deck().assets.load(path).ok()
    }
}
