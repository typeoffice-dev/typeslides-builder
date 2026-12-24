//! The kinds of build unit a presentation builds, and the key each unit's [`PartId`] carries.
//!
//! A slide's key and a master's key are their own: a deck that builds has no two slides and no
//! two masters on one key (`key-duplicate`). A layout's key is unique only among the layouts of
//! its master, and a key may hold any character, so a layout's unit key joins the master's key
//! and the layout's behind the byte length of the master's key: two different pairs never give
//! one key, and the key is never read back.

use typecore_registry::part::{PartId, PartKind};

use crate::layout::PartRef;

/// A slide.
pub const SLIDE: PartKind = PartKind("slide");
/// A slide layout.
pub const LAYOUT: PartKind = PartKind("layout");
/// A slide master.
pub const MASTER: PartKind = PartKind("master");
/// The notes master, one a deck: its unit key is [`NOTES_MASTER_KEY`].
pub const NOTES_MASTER: PartKind = PartKind("notesMaster");
/// The handout master, one a deck: its unit key is [`HANDOUT_MASTER_KEY`].
pub const HANDOUT_MASTER: PartKind = PartKind("handoutMaster");
/// The unit key of the deck's notes master.
pub const NOTES_MASTER_KEY: &str = "notesMaster";
/// The unit key of the deck's handout master.
pub const HANDOUT_MASTER_KEY: &str = "handoutMaster";

/// The two masters of the pages printed beside the slides: that of the notes pages and that of
/// the handouts. A deck writes each at most once, and each is one page of the notes size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PageMaster {
    Notes,
    Handout,
}

impl PageMaster {
    /// Both, in the order a file lists them.
    pub const ALL: [PageMaster; 2] = [PageMaster::Notes, PageMaster::Handout];

    /// The page master the unit `part` is; none for a unit of any other kind.
    #[must_use]
    pub fn of(part: &PartId) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.kind() == part.kind)
    }

    #[must_use]
    pub const fn kind(self) -> PartKind {
        match self {
            PageMaster::Notes => NOTES_MASTER,
            PageMaster::Handout => HANDOUT_MASTER,
        }
    }

    /// Its unit key, which its elements are keyed under too.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            PageMaster::Notes => NOTES_MASTER_KEY,
            PageMaster::Handout => HANDOUT_MASTER_KEY,
        }
    }

    /// Its unit.
    #[must_use]
    pub fn id(self) -> PartId {
        PartId::new(self.kind(), self.key())
    }

    /// The part of the deck it is.
    #[must_use]
    pub const fn part(self) -> PartRef {
        match self {
            PageMaster::Notes => PartRef::NotesMaster,
            PageMaster::Handout => PartRef::HandoutMaster,
        }
    }

    /// The component a deck writes it with.
    #[must_use]
    pub const fn component(self) -> &'static str {
        match self {
            PageMaster::Notes => "NotesMaster",
            PageMaster::Handout => "HandoutMaster",
        }
    }
}

/// The unit key of the layout keyed `layout` of the master keyed `master`:
/// `<byte length of master>:<master>/<layout>`.
pub fn layout_key(master: &str, layout: &str) -> String {
    format!("{}:{master}/{layout}", master.len())
}

/// The unit of the layout keyed `layout` of the master keyed `master`.
pub fn layout_id(master: &str, layout: &str) -> PartId {
    PartId::new(LAYOUT, &layout_key(master, layout))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn two_different_master_and_layout_pairs_never_give_one_key() {
        let keys = [
            "", "a", "b", "/", "a/b", "b/c", "1:a", "1", ":", "a:", "0:/", "1:a/b",
        ];
        let mut seen: BTreeMap<String, (&str, &str)> = BTreeMap::new();
        for master in keys {
            for layout in keys {
                if let Some(other) = seen.insert(layout_key(master, layout), (master, layout)) {
                    panic!("{other:?} and {:?} give one key", (master, layout));
                }
            }
        }
        assert_ne!(layout_key("a/b", "c"), layout_key("a", "b/c"));
        assert_eq!(layout_id("m", "title").key.as_ref(), "1:m/title");
    }

    #[test]
    fn a_page_master_is_told_by_its_unit() {
        for page in PageMaster::ALL {
            assert_eq!(PageMaster::of(&page.id()), Some(page));
        }
        assert_eq!(PageMaster::of(&PartId::new(MASTER, NOTES_MASTER_KEY)), None);
    }
}
