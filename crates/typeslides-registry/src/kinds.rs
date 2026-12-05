//! The kinds of build unit a presentation builds, and the key each unit's [`PartId`] carries.
//!
//! A slide's key and a master's key are their own: a deck that builds has no two slides and no
//! two masters on one key (`key-duplicate`). A layout's key is unique only among the layouts of
//! its master, and a key may hold any character, so a layout's unit key joins the master's key
//! and the layout's behind the byte length of the master's key: two different pairs never give
//! one key, and the key is never read back.

use typecore_registry::part::{PartId, PartKind};

/// A slide.
pub const SLIDE: PartKind = PartKind("slide");
/// A slide layout.
pub const LAYOUT: PartKind = PartKind("layout");
/// A slide master.
pub const MASTER: PartKind = PartKind("master");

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
}
