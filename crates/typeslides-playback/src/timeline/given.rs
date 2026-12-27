//! The names a reading gives what the slide's effects are aimed at, and what of them one strand
//! changed: a strand read before is played again with what it left (`docs/design/playback.md`,
//! 「슬라이드에서 일어난 일」).

use std::collections::BTreeMap;

use super::{TextRange, UnitTarget};
use crate::graphic::GraphicTarget;

/// What stands under each name changed: `None` for one that is gone.
type Changed<V> = BTreeMap<String, Option<V>>;

/// Values by name, and what stood under each name written since the changes were last taken.
#[derive(Debug)]
pub(super) struct Named<V> {
    now: BTreeMap<String, V>,
    before: Changed<V>,
}

impl<V> Default for Named<V> {
    fn default() -> Self {
        Self {
            now: BTreeMap::new(),
            before: BTreeMap::new(),
        }
    }
}

impl<V: Clone + PartialEq> Named<V> {
    pub(super) fn get(&self, name: &str) -> Option<&V> {
        self.now.get(name)
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.now.contains_key(name)
    }

    pub(super) fn insert(&mut self, name: String, value: V) {
        let before = self.now.insert(name.clone(), value);
        self.before.entry(name).or_insert(before);
    }

    pub(super) fn remove(&mut self, name: &str) {
        if let Some(before) = self.now.remove(name) {
            self.before.entry(name.to_owned()).or_insert(Some(before));
        }
    }

    pub(super) fn into_all(self) -> BTreeMap<String, V> {
        self.now
    }

    fn take_changed(&mut self) -> Changed<V> {
        std::mem::take(&mut self.before)
            .into_iter()
            .filter_map(|(name, before)| {
                let now = self.now.get(&name);
                (now != before.as_ref()).then(|| (name, now.cloned()))
            })
            .collect()
    }

    fn change(&mut self, changed: &Changed<V>) {
        for (name, value) in changed {
            match value {
                Some(value) => self.now.insert(name.clone(), value.clone()),
                None => self.now.remove(name),
            };
        }
    }
}

/// The names given so far.
#[derive(Debug, Default)]
pub(super) struct Given {
    /// Whether the first effect of each target, in sequence order, is an entrance.
    pub(super) entering: Named<bool>,
    pub(super) ranges: Named<TextRange>,
    pub(super) units: Named<UnitTarget>,
    /// The character ranges that play nothing, by the id they would have in `units`, and what is
    /// reported of each: nothing of one that covers no letter.
    pub(super) no_units: Named<Option<&'static str>>,
    pub(super) graphics: Named<GraphicTarget>,
}

/// What a strand changed of them, all in all.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Changes {
    entering: Changed<bool>,
    ranges: Changed<TextRange>,
    units: Changed<UnitTarget>,
    no_units: Changed<Option<&'static str>>,
    graphics: Changed<GraphicTarget>,
}

impl Changes {
    pub(super) fn is_empty(&self) -> bool {
        self.entering.is_empty()
            && self.ranges.is_empty()
            && self.units.is_empty()
            && self.no_units.is_empty()
            && self.graphics.is_empty()
    }
}

impl Given {
    /// What was changed since this was last asked.
    pub(super) fn take_changes(&mut self) -> Changes {
        Changes {
            entering: self.entering.take_changed(),
            ranges: self.ranges.take_changed(),
            units: self.units.take_changed(),
            no_units: self.no_units.take_changed(),
            graphics: self.graphics.take_changed(),
        }
    }

    /// Changes the names as a strand read before did.
    pub(super) fn change(&mut self, changes: &Changes) {
        self.entering.change(&changes.entering);
        self.ranges.change(&changes.ranges);
        self.units.change(&changes.units);
        self.no_units.change(&changes.no_units);
        self.graphics.change(&changes.graphics);
    }
}
