//! The slides, masters and slide layouts of a PPTX that came back from PowerPoint, keyed as
//! the deck it was exported from keys them: the export writes each slide's `p14:creationId`
//! from its key, and PowerPoint keeps it; a master and a slide layout keep their places.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_doc::Built;
use typeslides_model::deck::{Deck, Layout};
use typeslides_model::schema::p;
use typeslides_model::slide_ids::slide_creation_id;

use crate::DeckModel;

/// The new keys of units of a returned file, by the keys they have: `units` holds each one's own
/// key and, for one the deck knows, its key there, which the first unit known by it takes. A unit
/// whose own key another one takes is given the next free one, its key with a number.
fn new_keys(units: &[(&str, Option<&str>)]) -> BTreeMap<String, String> {
    let mut taken = BTreeSet::new();
    let known: Vec<Option<&str>> = units
        .iter()
        .map(|(_, known)| known.filter(|key| taken.insert(*key)))
        .collect();
    let mut used: BTreeSet<String> = units
        .iter()
        .map(|(own, _)| *own)
        .chain(taken.iter().copied())
        .map(str::to_owned)
        .collect();
    let mut keys = BTreeMap::new();
    for ((own, _), known) in units.iter().zip(known) {
        let key = match known {
            Some(known) => known.to_owned(),
            None if !taken.contains(own) => continue,
            None => {
                let mut numbered = (2..).map(|n: u32| format!("{own}-{n}"));
                let Some(free) = numbered.find(|key| !used.contains(key)) else {
                    continue;
                };
                used.insert(free.clone());
                free
            }
        };
        if key != *own {
            keys.insert((*own).to_owned(), key);
        }
    }
    keys
}

/// Renames each master of `deck` to the key the master at its place in `now` has, and each
/// slide layout to the key of the layout at its place in that master where both name the
/// same layout (`p:cSld@name`) or neither names one.
pub(super) fn rename_layouts(deck: &mut Deck, now: &Built) {
    let now = &DeckModel::of(now).deck.masters;
    let name = |l: &Layout| l.layout.c_sld.as_deref().and_then(|c| c.name.clone());
    let mut masters = Vec::new();
    let mut layouts = Vec::new();
    for (at, master) in deck.masters.iter().enumerate() {
        let then = now.get(at);
        masters.push((master.key.as_str(), then.map(|then| then.key.as_str())));
        layouts.extend(master.layouts.iter().enumerate().map(|(at, layout)| {
            let was = then.and_then(|then| then.layouts.get(at));
            let known = was.filter(|was| name(layout) == name(was));
            (layout.key.as_str(), known.map(|was| was.key.as_str()))
        }));
    }
    let (masters, layouts) = (new_keys(&masters), new_keys(&layouts));
    deck.rename_masters(&masters);
    deck.rename_layouts(&layouts);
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
/// written with to that slide's key. The identifier goes where the slide of `now` states none:
/// its key says it.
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
    let known = |slide: &p::Slide| slide_id(slide).and_then(|id| written.get(&id).copied());
    let slides: Vec<_> = deck
        .slides
        .iter()
        .map(|s| (s.key.as_str(), known(&s.slide)))
        .collect();
    let keys = new_keys(&slides);
    deck.rename_slides(&keys);
    for slide in &mut deck.slides {
        if slide_id(&slide.slide) == Some(slide_creation_id(&slide.key))
            && unstated.contains(slide.key.as_str())
        {
            take_slide_id(&mut Arc::make_mut(slide).slide);
        }
    }
}
