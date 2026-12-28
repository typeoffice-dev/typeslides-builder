//! The slides, masters and slide layouts of a PPTX that came back from PowerPoint, keyed as
//! the deck it was exported from keys them: the export writes each slide's `p14:creationId`
//! from its key, and PowerPoint keeps it; a master and a slide layout keep their places.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typeslides_model::deck::{Deck, Layout};
use typeslides_model::schema::p;
use typeslides_model::slide_ids::slide_creation_id;

use crate::DeckModel;

/// Renames each master of `deck` to the key the master at its place in `now` has, and each
/// slide layout to the key of the layout at its place in that master where both name the
/// same layout (`p:cSld@name`) or neither names one, with every slide that follows it.
pub(super) fn rename_layouts(deck: &mut Deck, now: &Built) {
    let mut renamed: BTreeMap<String, String> = BTreeMap::new();
    let now_model = DeckModel::of(now);
    for (master, then) in deck.masters.iter_mut().zip(&now_model.deck.masters) {
        master.key.clone_from(&then.key);
        for (layout, was) in master.layouts.iter_mut().zip(&then.layouts) {
            let name = |l: &Layout| l.layout.c_sld.as_deref().and_then(|c| c.name.clone());
            if name(layout) == name(was) && layout.key != was.key {
                renamed.insert(layout.key.clone(), was.key.clone());
            }
        }
    }
    // Keys the renaming frees or takes are swapped as a whole, so no two layouts share one.
    for master in &mut deck.masters {
        for layout in &mut master.layouts {
            if let Some(to) = renamed.get(&layout.key) {
                layout.key.clone_from(to);
            }
        }
    }
    for slide in &mut deck.slides {
        if let Some(to) = renamed.get(&slide.layout) {
            Arc::make_mut(slide).layout.clone_from(to);
        }
    }
}

/// The `p14:creationId` the common slide data of a slide holds.
fn slide_id(slide: &p::Slide) -> Option<i64> {
    slide
        .c_sld
        .as_deref()?
        .ext_lst
        .as_deref()?
        .ext
        .iter()
        .find_map(|e| e.creation_id.as_deref()?.val)
}

/// Takes the `p14:creationId` out of the common slide data of `slide`, with what nothing else is
/// left in.
fn take_slide_id(slide: &mut p::Slide) {
    let Some(data) = slide.c_sld.as_deref_mut() else {
        return;
    };
    let Some(list) = data.ext_lst.as_deref_mut() else {
        return;
    };
    list.ext.retain(|e| e.creation_id.is_none());
    if list.ext.is_empty() {
        data.ext_lst = None;
    }
}

/// Renames each slide of `deck` whose `p14:creationId` is the one a slide of `now` was
/// written with to that slide's key, with every reference to it: the sections, and the
/// relationships of the presentation, the masters, the slide layouts, the slides and their
/// notes. A slide whose name another one takes now is given the next free name. The identifier
/// goes where the slide of `now` states none: its key says it.
pub(super) fn rename_slides(deck: &mut Deck, now: &Built) {
    let now = &DeckModel::of(now).deck.slides;
    let written: BTreeMap<i64, &str> = now
        .iter()
        .map(|s| {
            (
                slide_id(&s.slide).unwrap_or_else(|| slide_creation_id(&s.key)),
                s.key.as_str(),
            )
        })
        .collect();
    let unstated: BTreeSet<&str> = now
        .iter()
        .filter(|s| slide_id(&s.slide).is_none())
        .map(|s| s.key.as_str())
        .collect();
    let mut renamed: BTreeMap<String, String> = BTreeMap::new();
    for slide in &deck.slides {
        if let Some(key) = slide_id(&slide.slide).and_then(|id| written.get(&id)) {
            renamed.insert(slide.key.clone(), (*key).to_string());
        }
    }
    if renamed.is_empty() {
        return;
    }
    let taken: BTreeSet<String> = renamed.values().cloned().collect();
    let mut used: BTreeSet<String> = taken.clone();
    for slide in &deck.slides {
        if renamed.contains_key(&slide.key) {
            continue;
        }
        if taken.contains(&slide.key) {
            let mut n = 2;
            let mut key = format!("{}-{n}", slide.key);
            while used.contains(&key) || deck.slides.iter().any(|s| s.key == key) {
                n += 1;
                key = format!("{}-{n}", slide.key);
            }
            used.insert(key.clone());
            renamed.insert(slide.key.clone(), key);
        }
    }
    let rename = |key: &mut String| {
        if let Some(to) = renamed.get(key.as_str()) {
            key.clone_from(to);
        }
    };
    let relink = |rels: &mut Vec<Relationship>| {
        for rel in rels {
            if let RelTarget::Product(ProductTarget::Unit(key)) = &mut rel.target
                && let Some(to) = renamed.get(key.as_str())
            {
                key.clone_from(to);
            }
        }
    };
    relink(&mut deck.presentation_rels);
    for master in &mut deck.masters {
        relink(&mut master.rels);
        for layout in &mut master.layouts {
            relink(&mut layout.rels);
        }
    }
    for slide in &mut deck.slides {
        let slide = Arc::make_mut(slide);
        rename(&mut slide.key);
        relink(&mut slide.rels);
        if slide_id(&slide.slide) == Some(slide_creation_id(&slide.key))
            && unstated.contains(slide.key.as_str())
        {
            take_slide_id(&mut slide.slide);
        }
        if let Some(notes) = &mut slide.notes {
            relink(&mut notes.rels);
        }
    }
    for section in &mut deck.sections {
        section.slides.iter_mut().for_each(rename);
    }
}
