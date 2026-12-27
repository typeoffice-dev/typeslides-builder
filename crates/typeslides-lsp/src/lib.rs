//! The presentation's part of the queries an editor asks of a deck's TSX ([`Slides`]): the
//! deck's analysis with its layout report and context, the completion values a deck gives a prop
//! and the deck's navigation, over the shared queries (`typecore_lsp`); with the `server`
//! feature, the `typeslides/*` requests and the server `typeslides lsp` runs (`serve`).

mod navigation;
mod slides;
mod values;

pub use navigation::{definition_at, rename_at};
pub use slides::Slides;
#[cfg(feature = "server")]
pub use slides::{
    ALLOWED_CHILDREN, BUILT, CATALOG, CatalogParams, DESCRIBE_DECK, DeckParams, LAYOUT_REPORT,
    LayoutReportParams, RENDER, serve,
};
pub use values::{
    DeckValue, PRESENTATION_COMPLETION, ValueAsked, ValueFacts, ValuesOf, value_asked,
    value_entries, values_of,
};
