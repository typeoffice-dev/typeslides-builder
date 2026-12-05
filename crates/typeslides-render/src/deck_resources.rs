//! A deck's files and parts as the drawers read them ([`DrawingResources`]).

use std::sync::Arc;

use typecore_model::parts::{Chart, Diagram, ExtendedChart};
use typeslides_model::deck::Deck;

use typecore_draw::Link;
use typecore_model::relationship::Relationship;
use typecore_model::schema::a;

use crate::hyperlink;
use typecore_render::resources::{DrawingFiles, DrawingResources, LinkTargets};

/// The files and DrawingML parts of a deck, and where its links go.
pub(crate) struct DeckResources<'d>(pub &'d Deck);

impl DrawingFiles for DeckResources<'_> {
    fn file(&self, path: &str) -> Option<Arc<[u8]>> {
        self.0.assets.load(path).ok()
    }
}

impl<'d> DrawingResources<'d> for DeckResources<'d> {
    fn chart(&self, index: usize) -> Option<&'d Chart> {
        self.0.charts.get(index).map(|held| &**held)
    }

    fn extended_chart(&self, index: usize) -> Option<&'d ExtendedChart> {
        self.0.extended_charts.get(index).map(|held| &**held)
    }

    fn diagram(&self, index: usize) -> Option<&'d Diagram> {
        self.0.diagrams.get(index).map(|held| &**held)
    }
}

impl LinkTargets for DeckResources<'_> {
    fn link(&self, link: &a::Hyperlink, rels: &[Relationship]) -> Option<Link> {
        hyperlink::link(link, rels, self.0)
    }
}
