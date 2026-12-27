//! The keys of a deck's slides: each its part name's stem, and no two alike.

use std::collections::{HashMap, HashSet};

/// The keys given so far.
#[derive(Default)]
pub(super) struct Keys {
    given: HashSet<String>,
    /// The number the next key of a stem that is taken ends in.
    next: HashMap<String, usize>,
}

impl Keys {
    /// `stem` as a key, with the next free number after it when a slide has it already: parts of
    /// two folders may share a file name, and a slide list may name one part twice.
    pub(super) fn free(&mut self, stem: String) -> String {
        if self.given.insert(stem.clone()) {
            return stem;
        }
        let next = self.next.entry(stem.clone()).or_insert(2);
        loop {
            let key = format!("{stem}-{next}");
            *next += 1;
            if self.given.insert(key.clone()) {
                return key;
            }
        }
    }
}
