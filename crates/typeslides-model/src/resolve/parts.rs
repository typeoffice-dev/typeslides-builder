//! The parts a scope reads: the master it inherits from (a slide master or the notes
//! master) and the part it draws on (a slide or a notes page).

use std::sync::Arc;

use super::above::Above;
use super::{MasterTextStyle, ResolveError, Scope, builtin};
use crate::deck::{Deck, HandoutMaster, Master, Notes, NotesMaster, Slide};
use crate::schema::p;
use typecore_model::parts::ThemeOverride;
use typecore_model::relationship::Relationship;
use typecore_model::schema::a;

/// The key the notes master's values are told apart by, as [`crate::deck::PreservedPart`]
/// names the part.
pub const NOTES_MASTER_KEY: &str = "notesMaster";

/// The key the handout master's values are told apart by.
pub const HANDOUT_MASTER_KEY: &str = "handoutMaster";

/// The master a scope inherits from: a slide master, or the notes master a notes page
/// inherits from.
#[derive(Debug, Clone, Copy)]
pub(super) enum MasterPart<'a> {
    Slide(&'a Master),
    Notes(&'a NotesMaster),
    Handout(&'a HandoutMaster),
}

impl<'a> MasterPart<'a> {
    /// Whether the master has text styles for its titles and bodies. A handout master has none:
    /// the words on it take the presentation's default text style.
    pub(super) fn states_text_styles(self) -> bool {
        !matches!(self, MasterPart::Handout(_))
    }

    pub(super) fn key(self) -> &'a str {
        match self {
            MasterPart::Slide(m) => &m.key,
            MasterPart::Notes(_) => NOTES_MASTER_KEY,
            MasterPart::Handout(_) => HANDOUT_MASTER_KEY,
        }
    }

    pub(super) fn c_sld(self) -> Option<&'a p::CommonSlideData> {
        match self {
            MasterPart::Slide(m) => m.master.c_sld.as_deref(),
            MasterPart::Notes(m) => m.master.c_sld.as_deref(),
            MasterPart::Handout(m) => m.master.c_sld.as_deref(),
        }
    }

    pub(super) fn clr_map(self) -> Option<&'a a::ColorMapping> {
        match self {
            MasterPart::Slide(m) => m.master.clr_map.as_deref(),
            MasterPart::Notes(m) => m.master.clr_map.as_deref(),
            MasterPart::Handout(m) => m.master.clr_map.as_deref(),
        }
    }

    pub(super) fn theme(self) -> &'a a::OfficeStyleSheet {
        match self {
            MasterPart::Slide(m) => &m.theme,
            MasterPart::Notes(m) => &m.theme,
            MasterPart::Handout(m) => &m.theme,
        }
    }

    /// What the theme part refers to: the pictures in its fill styles.
    pub(super) fn theme_rels(self) -> &'a [Relationship] {
        match self {
            MasterPart::Slide(m) => &m.theme_rels,
            MasterPart::Notes(m) => &m.theme_rels,
            MasterPart::Handout(m) => &m.theme_rels,
        }
    }

    pub(super) fn rels(self) -> &'a [Relationship] {
        match self {
            MasterPart::Slide(m) => &m.rels,
            MasterPart::Notes(m) => &m.rels,
            MasterPart::Handout(m) => &m.rels,
        }
    }

    /// The text style `style` the master states. A notes master has one, `p:notesStyle`, for
    /// the notes and the slide image of its pages.
    pub(super) fn text_style(self, style: MasterTextStyle) -> Option<&'a a::TextListStyle> {
        match self {
            MasterPart::Slide(m) => {
                let tx = m.master.tx_styles.as_deref()?;
                match style {
                    MasterTextStyle::Title => tx.title_style.as_deref(),
                    MasterTextStyle::Body => tx.body_style.as_deref(),
                    MasterTextStyle::Other => tx.other_style.as_deref(),
                }
            }
            MasterPart::Notes(m) if style != MasterTextStyle::Other => {
                m.master.notes_style.as_deref()
            }
            MasterPart::Notes(_) | MasterPart::Handout(_) => None,
        }
    }

    /// PowerPoint's built-in text style in the place of `style` where the master states none.
    pub(super) fn built_in_style(self, style: MasterTextStyle) -> &'static a::TextListStyle {
        match self {
            MasterPart::Notes(_) if style != MasterTextStyle::Other => builtin::notes(),
            _ => builtin::style(style),
        }
    }
}

/// The part a scope draws on: a slide, or a slide's notes page.
#[derive(Debug, Clone, Copy)]
pub(super) enum OwnPart<'a> {
    Slide(&'a Slide),
    Notes(&'a Notes),
}

impl<'a> OwnPart<'a> {
    pub(super) fn theme_override(self) -> Option<&'a ThemeOverride> {
        match self {
            OwnPart::Slide(s) => s.theme_override.as_ref(),
            OwnPart::Notes(n) => n.theme_override.as_ref(),
        }
    }

    pub(super) fn rels(self) -> &'a [Relationship] {
        match self {
            OwnPart::Slide(s) => &s.rels,
            OwnPart::Notes(n) => &n.rels,
        }
    }

    pub(super) fn c_sld(self) -> Option<&'a p::CommonSlideData> {
        match self {
            OwnPart::Slide(s) => s.slide.c_sld.as_deref(),
            OwnPart::Notes(n) => n.notes.c_sld.as_deref(),
        }
    }

    pub(super) fn clr_map_ovr(self) -> Option<&'a a::ColorMappingOverride> {
        match self {
            OwnPart::Slide(s) => s.slide.clr_map_ovr.as_deref(),
            OwnPart::Notes(n) => n.notes.clr_map_ovr.as_deref(),
        }
    }

    pub(super) fn show_master_sp(self) -> Option<bool> {
        match self {
            OwnPart::Slide(s) => s.slide.show_master_sp,
            OwnPart::Notes(n) => n.notes.show_master_sp,
        }
    }
}

impl<'a> Scope<'a> {
    /// The notes page of the slide at `index`, inheriting from the notes master: its
    /// placeholders pair with the master's by type alone, its colours map through the
    /// master's map unless it overrides it, and `p:notesStyle` stands for every master
    /// text style.
    pub fn notes(deck: &'a Deck, index: usize) -> Result<Self, ResolveError> {
        let master = deck
            .notes_master
            .as_ref()
            .ok_or(ResolveError::NoNotesMaster)?;
        Self::notes_under(deck, index, master)
    }

    /// The notes page of the slide at `index`, inheriting from `master` in place of the
    /// deck's notes master.
    pub fn notes_under(
        deck: &'a Deck,
        index: usize,
        master: &'a NotesMaster,
    ) -> Result<Self, ResolveError> {
        let slide = deck.slides.get(index).ok_or(ResolveError::NoSlide(index))?;
        let notes = slide.notes.as_ref().ok_or(ResolveError::NoNotes(index))?;
        Ok(Self::notes_page(deck, notes, master))
    }

    /// The notes page `notes`, inheriting from `master`: a page the deck does not hold, such as
    /// the one a slide without notes gets when its first letter of notes is typed.
    #[must_use]
    pub fn notes_page(deck: &'a Deck, notes: &'a Notes, master: &'a NotesMaster) -> Self {
        let master = MasterPart::Notes(master);
        Scope {
            deck,
            master,
            layout: None,
            slide: Some(OwnPart::Notes(notes)),
            above: Arc::new(Above::of(None, master.c_sld())),
            drawn_in: None,
            framed: None,
        }
    }

    /// The notes master, which inherits only its own text style and the presentation's.
    pub fn notes_master(deck: &'a Deck) -> Result<Self, ResolveError> {
        let master = deck
            .notes_master
            .as_ref()
            .ok_or(ResolveError::NoNotesMaster)?;
        Ok(Self::notes_master_of(deck, master))
    }

    /// The handout master, which inherits only the presentation's text style.
    pub fn handout_master(deck: &'a Deck) -> Result<Self, ResolveError> {
        let master = deck
            .handout_master
            .as_ref()
            .ok_or(ResolveError::NoHandoutMaster)?;
        Ok(Self::handout_master_of(deck, master))
    }

    /// `master` in place of the deck's handout master.
    #[must_use]
    pub fn handout_master_of(deck: &'a Deck, master: &'a HandoutMaster) -> Self {
        Scope {
            deck,
            master: MasterPart::Handout(master),
            layout: None,
            slide: None,
            above: Arc::default(),
            drawn_in: None,
            framed: None,
        }
    }

    /// `master` in place of the deck's notes master.
    #[must_use]
    pub fn notes_master_of(deck: &'a Deck, master: &'a NotesMaster) -> Self {
        Scope {
            deck,
            master: MasterPart::Notes(master),
            layout: None,
            slide: None,
            above: Arc::default(),
            drawn_in: None,
            framed: None,
        }
    }
}
