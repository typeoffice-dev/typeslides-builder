//! Rendering: the model turned into a display list.
//!
//! [`render_slide`] draws one slide of a deck as a `typecore-draw`
//! display list, which every backend (screen, PNG, SVG, PDF) reads. The
//! drawing rules are SlideGlance 1's renderer, ported from SVG strings to
//! display list items: what SVG left to the viewer (`objectBoundingBox`
//! units, `<marker>`, `<use>`) is decided here before an item is made.
//!
//! [`render_notes_page`] draws a slide's notes page as PowerPoint prints it,
//! [`render_notes_text`] its notes as pages of text alone, and
//! [`render_notes_pane`] its notes page's body as one column the width of a notes pane.
//! [`render_outline_slide`] draws a slide's title and bodies as the outline view lists them.
//!
//! [`render_master_page`] draws a slide master or a slide layout as a page of its own, as the
//! slide master view shows it, [`render_page_master`] the notes master or the handout master as
//! its view shows it, and [`render_layout`] a slide layout's picture in a gallery.
//!
//! [`draw_slide`] draws a slide as an app shows it: with what its text was
//! drawn in, and in place of a slide whose text waits for a face that has not
//! arrived, the groups it waits for.
//!
//! [`boxes`] answers where a drawn slide's elements and words are: each
//! keyed group's box, the element at a point, and, when
//! [`RenderOptions::text_geometry`] asked, every character, range and
//! search hit of its shapes and table cells.
//!
//! A shape's text is drawn in the faces [`RenderOptions::text`] names, the
//! glyphs `typeslides-text` placed; [`Rendered::faces`] holds those faces
//! for a backend to outline. What the renderer does not draw yet (charts,
//! diagrams) is left out and reported in [`Rendered::not_drawn`], or refused
//! with `RenderError::NotImplemented` when the caller asks for every
//! feature ([`Unported::Refuse`]). What it draws approximately is reported in
//! [`Rendered::approximated`] and never refused.

// Where the TypeCORE checkout the tests read stands, resolved through `cargo metadata`.
pub mod boxes;
mod canvas;
mod chart_shapes;
mod column;
mod deck_resources;
mod diagram_shapes;
mod diagram_whole;
mod drawing;
mod failure;
mod frame_shapes;
mod grayscale;
mod hyperlink;
pub mod inheritance;
mod ink;
pub(crate) mod notes;
mod ole;
mod outline_view;
pub mod print;
mod slide;
mod table;
#[cfg(test)]
#[path = "../../typeslides-model/tests/typecore/mod.rs"]
mod typecore_dir;
mod units;

#[cfg(test)]
mod test_support;

pub use drawing::{SlideDrawing, draw_slide};
pub use failure::resolve_failure;
pub use grayscale::ColourMode;
pub use hyperlink::{CUSTOM_SHOW, slide_fragment};
pub use ink::{InkBudget, PartStrokes, PlacedInk, SLIDE_INK_POINTS, slide_ink_assets, slide_inks};
pub use notes::{
    NotesPaneOptions, NotesTextOptions, notes_size, notes_text, render_notes_composing,
    render_notes_page, render_notes_pane, render_notes_pane_composing, render_notes_text,
    render_notes_view,
};
pub use outline_view::{
    OutlineOptions, OutlineRow, outline_rows, render_outline_slide, render_outline_slide_composing,
};
pub use slide::{
    Approximated, ChartPart, Composing, ElementStyle, FormatPart, GraphicPartBox, HandoutSlides,
    InsertButton, InsertGlyph, InsertOffer, InsertSizes, MasterPage, NotDrawn, PagePlaceholder,
    Recolour, RenderOptions, Rendered, SlideElements, TextAt, TextFormat, TextRangeBox,
    TextUnitPlace, Undrawn, Unported, background_key, chart_point_key, handout_slide_boxes,
    insert_buttons, insert_glyph, letter_key, master_page_count, master_page_key,
    master_page_of_slide, master_page_placeholders, master_pages, page_master_placeholders,
    paragraph_key, render_composing, render_element, render_layout, render_master_composing,
    render_master_page, render_page_master, render_page_master_composing, render_slide,
    slide_number, slide_size, word_key,
};
pub use typecore_render::text::{Composed, Faces, TextFonts};
