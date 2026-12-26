//! A slide's notes drawn as pages: the notes page as PowerPoint prints it,
//! from the notes master and the notes page's shapes with the picture of the
//! slide ([`render_notes_page`]), the notes page as the notes page view shows it
//! ([`render_notes_view`]) and its body as edits not built yet leave it
//! ([`render_notes_composing`]), pages of the notes' text alone
//! ([`render_notes_text`]), and the notes as the notes pane shows them
//! ([`render_notes_pane`]) with its body as edits not built yet leave it
//! ([`render_notes_pane_composing`]).

pub(crate) mod page;
mod pane;
mod split;
pub(crate) mod text;
mod view;

pub use page::{notes_size, render_notes_page};
pub use pane::{NotesPaneOptions, render_notes_pane, render_notes_pane_composing};
pub use text::{NotesTextOptions, notes_text, render_notes_text};
pub(crate) use view::body_foot;
pub use view::{render_notes_composing, render_notes_view};

#[cfg(test)]
mod tests;
