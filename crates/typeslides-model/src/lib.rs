//! The presentation model: slides, masters, layouts, shapes, text, tables, charts, pictures and animations, aligned with PPTX.
//!
//! Element identifiers are made from provenance (source file, JSX element path, explicit key),
//! never from build order, so undo, copy and insert never renumber other elements.

// The deck model nests deep enough that the compiler checks a shared deck or slide is `Send`
// and `Sync` past its default depth.
#![recursion_limit = "256"]

use typecore_ooxml::{Element, ReadError};

pub mod canvas;
pub mod deck;
pub mod default_theme;
pub mod effects;
pub mod element;
pub mod facets;
pub mod graphic_data;
pub mod grid;
pub mod motion;
pub mod names;
pub mod page_master;
pub mod placeholders;
pub mod plays;
pub mod references;
pub mod resolve;
pub mod schema;
pub mod slide_ids;
pub mod table_styles;
pub mod theme_variants;
pub mod timing;
pub mod timing_shapes;

/// Reads a part whose root element is `T` with the presentation's reader
/// ([`schema::PRESENTATION_READER`]): every `mc:Choice` whose required namespaces the model
/// generates or reads the content of is typed, and the PresentationML elements at DrawingML's
/// shared positions are read.
pub fn read_part<T: Element>(xml: &[u8]) -> Result<T, ReadError> {
    schema::PRESENTATION_READER.read(xml)
}
