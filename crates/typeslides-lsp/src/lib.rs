//! The presentation's language server ([`Slides`]): the deck's analysis with its layout report
//! and context, the completion values a deck gives a prop, the deck's navigation, and the
//! `typeslides/*` requests, over the shared server (`typecore_lsp`); `typeslides lsp` runs it
//! ([`serve`]).

mod navigation;
mod slides;
mod values;

pub use slides::{
    ALLOWED_CHILDREN, BUILT, CATALOG, CatalogParams, DESCRIBE_DECK, DeckParams, LAYOUT_REPORT,
    LayoutReportParams, RENDER, Slides, serve,
};
pub use values::PRESENTATION_COMPLETION;
