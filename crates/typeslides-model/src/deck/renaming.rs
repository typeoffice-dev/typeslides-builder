//! New keys for the masters, slide layouts and slides of a deck, taken by everything that names
//! them.

use std::collections::BTreeMap;
use std::sync::Arc;

use typecore_model::relationship::{ProductTarget, RelTarget};

use super::Deck;

/// Makes `key` the one `keys` holds for it, where they hold one.
fn rename(key: &mut String, keys: &BTreeMap<String, String>) {
    if let Some(to) = keys.get(key.as_str()) {
        key.clone_from(to);
    }
}

impl Deck {
    /// Gives each slide the key `keys` holds for the one it has. Its section, the relationships
    /// that lead to it and the preserved parts it or its notes page relates name it by that key.
    pub fn rename_slides(&mut self, keys: &BTreeMap<String, String>) {
        let related = self.all_rels_mut().into_iter().flatten();
        for target in related.map(|rel| &mut rel.target) {
            rename_target(target, keys);
        }
        for slide in &mut self.slides {
            rename(&mut Arc::make_mut(slide).key, keys);
        }
        for key in self.sections.iter_mut().flat_map(|s| &mut s.slides) {
            rename(key, keys);
        }
        let kept = self.preserved_parts.iter_mut().flat_map(|p| &mut p.rels);
        for target in kept.map(|rel| &mut rel.target) {
            rename_target(target, keys);
        }
        self.rename_relating(&["slide", "notes"], keys);
    }

    /// Gives each slide layout the key `keys` holds for the one it has. The slides that follow it
    /// and the preserved parts it relates name it by that key.
    pub fn rename_layouts(&mut self, keys: &BTreeMap<String, String>) {
        for layout in self.masters.iter_mut().flat_map(|m| &mut m.layouts) {
            rename(&mut layout.key, keys);
        }
        for slide in &mut self.slides {
            if keys.contains_key(&slide.layout) {
                rename(&mut Arc::make_mut(slide).layout, keys);
            }
        }
        self.rename_relating(&["layout"], keys);
    }

    /// Gives each slide master the key `keys` holds for the one it has. The preserved parts it
    /// relates name it by that key.
    pub fn rename_masters(&mut self, keys: &BTreeMap<String, String>) {
        for master in &mut self.masters {
            rename(&mut master.key, keys);
        }
        self.rename_relating(&["master"], keys);
    }

    /// Has the preserved parts that a part of one of the `kinds` relates name it by the key
    /// `keys` holds for its own.
    fn rename_relating(&mut self, kinds: &[&str], keys: &BTreeMap<String, String>) {
        for part in &mut self.preserved_parts {
            if let Some((kind, key)) = part.from.split_once(':')
                && kinds.contains(&kind)
                && let Some(to) = keys.get(key)
            {
                part.from = format!("{kind}:{to}");
            }
        }
    }
}

/// Makes `target`, where it is a slide, the one `keys` holds for it.
fn rename_target(target: &mut RelTarget, keys: &BTreeMap<String, String>) {
    if let RelTarget::Product(ProductTarget::Unit(key)) = target {
        rename(key, keys);
    }
}
