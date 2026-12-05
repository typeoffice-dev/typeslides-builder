//! A slide's notes drawn as pages: the notes page as PowerPoint prints it,
//! from the notes master and the notes page's shapes with the picture of the
//! slide ([`render_notes_page`]), pages of the notes' text alone
//! ([`render_notes_text`]), and the notes as the notes pane shows them
//! ([`render_notes_pane`]).

mod page;
mod split;
mod text;

pub use page::render_notes_page;
pub use text::{
    NotesPaneOptions, NotesTextOptions, notes_text, render_notes_pane, render_notes_text,
};

#[cfg(test)]
mod tests;
