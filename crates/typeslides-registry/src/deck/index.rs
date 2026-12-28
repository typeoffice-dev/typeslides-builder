//! The presentation's lookups over a build's sites ([`Sites`]) by where a part stands in the
//! deck ([`PartRef`]): the unit of a part and the part of a unit, and the sites of one part.
//! A slide is found by its index among the units, a master and a slide layout through the
//! parts outside the units, which hold a master's run under the master and under each of its
//! layouts.
//!
//! Bound: one entry per master and per slide layout in the parts outside the units, made again
//! only by a build that builds a master anew; released with the build.

use std::collections::BTreeMap;
use std::sync::Arc;

use typeslides_model::deck::{Deck, Master};

use crate::kinds::{
    HANDOUT_MASTER, HANDOUT_MASTER_KEY, LAYOUT, MASTER, NOTES_MASTER, NOTES_MASTER_KEY, PageMaster,
    SLIDE, layout_id, layout_key,
};
use crate::layout::PartRef;
use typecore_registry::node::Source;
use typecore_registry::part::PartId;
use typecore_registry::sites::{ShapeSite, Sites};

/// The build unit at `part` of `deck`: a slide by its key, a master by its key, a slide layout
/// by its master's key and its own ([`layout_id`]), the notes master and the handout master by
/// their one key each. `None` for a part `deck` lacks.
#[must_use]
pub fn part_id(deck: &Deck, part: PartRef) -> Option<PartId> {
    match part {
        PartRef::NotesMaster => deck
            .notes_master
            .as_ref()
            .map(|_| PartId::new(NOTES_MASTER, NOTES_MASTER_KEY)),
        PartRef::HandoutMaster => deck
            .handout_master
            .as_ref()
            .map(|_| PartId::new(HANDOUT_MASTER, HANDOUT_MASTER_KEY)),
        PartRef::Slide(s) => Some(PartId::new(SLIDE, &deck.slides.get(s)?.key)),
        PartRef::Master(m) => Some(PartId::new(MASTER, &deck.masters.get(m)?.key)),
        PartRef::Layout { master, layout } => {
            let master = deck.masters.get(master)?;
            Some(layout_id(&master.key, &master.layouts.get(layout)?.key))
        }
    }
}

/// The position in `deck`, the build `sites` were written by, of the unit `id`: a slide
/// through the slide table, a master and a slide layout by their keys. `None` for a unit the
/// build lacks or a kind a presentation does not build.
#[must_use]
pub fn part_at(sites: &Sites, deck: &Deck, id: &PartId) -> Option<PartRef> {
    match id.kind {
        SLIDE => sites.unit_keyed(SLIDE, &id.key).map(PartRef::Slide),
        MASTER => deck
            .masters
            .iter()
            .position(|m| *m.key == *id.key)
            .map(PartRef::Master),
        LAYOUT => deck.masters.iter().enumerate().find_map(|(master, m)| {
            m.layouts
                .iter()
                .position(|l| layout_key(&m.key, &l.key) == *id.key)
                .map(|layout| PartRef::Layout { master, layout })
        }),
        NOTES_MASTER => deck
            .notes_master
            .as_ref()
            .and(Some(PartRef::NotesMaster))
            .filter(|_| *id.key == *NOTES_MASTER_KEY),
        HANDOUT_MASTER => deck
            .handout_master
            .as_ref()
            .and(Some(PartRef::HandoutMaster))
            .filter(|_| *id.key == *HANDOUT_MASTER_KEY),
        _ => None,
    }
}

/// Whether the sources `sites` were built from write the page master `page`. A deck that writes
/// notes and no notes master holds the one the build makes, and its sources write none.
#[must_use]
pub fn states_page_master(sites: &Sites, page: PageMaster) -> bool {
    sites.root(page.kind(), page.key()).is_some()
}

/// The part of `deck` whose drawing keys start with `key`: a slide found by its key in `sites`, a
/// master or a slide layout by its own key among the masters, and a page master, whose key no deck
/// chooses, after them. `None` for a key of none of them.
#[must_use]
pub fn part_keyed(sites: &Sites, deck: &Deck, key: &str) -> Option<PartRef> {
    if let Some(slide) = sites.unit_keyed(SLIDE, key) {
        return Some(PartRef::Slide(slide));
    }
    let among_masters = deck.masters.iter().enumerate().find_map(|(m, master)| {
        if master.key == key {
            return Some(PartRef::Master(m));
        }
        let layout = master.layouts.iter().position(|l| l.key == key)?;
        Some(PartRef::Layout { master: m, layout })
    });
    among_masters.or_else(|| {
        let page = PageMaster::ALL.into_iter().find(|p| p.key() == key)?;
        part_at(sites, deck, &page.id())
    })
}

/// The shape sites of `part`'s build: a slide's own, or a master's with its slide layouts'
/// (filter by [`ShapeSite::of`]). Empty for a part the build did not make.
#[must_use]
pub fn part_sites<'s>(sites: &'s Sites, deck: &Deck, part: PartRef) -> &'s [ShapeSite] {
    match part {
        PartRef::Slide(s) => sites.unit_run(s),
        PartRef::Master(m) | PartRef::Layout { master: m, .. } => deck
            .masters
            .get(m)
            .map_or(&[], |master| sites.run(MASTER, &master.key)),
        PartRef::NotesMaster => sites.run(NOTES_MASTER, NOTES_MASTER_KEY),
        PartRef::HandoutMaster => sites.run(HANDOUT_MASTER, HANDOUT_MASTER_KEY),
    }
}

/// The element of `part` at `location` in its shape tree, reading that part's sites only.
#[must_use]
pub fn shape_at<'s>(
    sites: &'s Sites,
    deck: &Deck,
    part: PartRef,
    location: &[usize],
) -> Option<&'s ShapeSite> {
    match part {
        PartRef::Slide(s) => sites.unit_shape_at(s, location),
        PartRef::Master(m) => sites.shape_at(MASTER, &deck.masters.get(m)?.key, location),
        PartRef::Layout { master, layout } => {
            let key = layout_of(deck, master, layout)?;
            sites.shape_at(LAYOUT, &key, location)
        }
        PartRef::NotesMaster => sites.shape_at(NOTES_MASTER, NOTES_MASTER_KEY, location),
        PartRef::HandoutMaster => sites.shape_at(HANDOUT_MASTER, HANDOUT_MASTER_KEY, location),
    }
}

/// How many elements of `part` were written at `source`, reading that part's sites only.
#[must_use]
pub fn written_at(sites: &Sites, deck: &Deck, part: PartRef, source: &Source) -> usize {
    match part {
        PartRef::Slide(s) => sites.unit_written_at(s, source),
        PartRef::Master(m) => deck
            .masters
            .get(m)
            .map_or(0, |master| sites.written_at(MASTER, &master.key, source)),
        PartRef::Layout { master, layout } => {
            layout_of(deck, master, layout).map_or(0, |key| sites.written_at(LAYOUT, &key, source))
        }
        PartRef::NotesMaster => sites.written_at(NOTES_MASTER, NOTES_MASTER_KEY, source),
        PartRef::HandoutMaster => sites.written_at(HANDOUT_MASTER, HANDOUT_MASTER_KEY, source),
    }
}

/// How many elements of `part` were written at `source` through the calls `call_stack`
/// (innermost first): the copies one element made in one run of the function components
/// around it. Reads that part's sites only.
#[must_use]
pub fn written_through(
    sites: &Sites,
    deck: &Deck,
    part: PartRef,
    source: &Source,
    call_stack: &[Source],
) -> usize {
    match part {
        PartRef::Slide(s) => sites.unit_written_through(s, source, call_stack),
        PartRef::Master(m) => deck.masters.get(m).map_or(0, |master| {
            sites.written_through(MASTER, &master.key, source, call_stack)
        }),
        PartRef::Layout { master, layout } => layout_of(deck, master, layout).map_or(0, |key| {
            sites.written_through(LAYOUT, &key, source, call_stack)
        }),
        PartRef::NotesMaster => {
            sites.written_through(NOTES_MASTER, NOTES_MASTER_KEY, source, call_stack)
        }
        PartRef::HandoutMaster => {
            sites.written_through(HANDOUT_MASTER, HANDOUT_MASTER_KEY, source, call_stack)
        }
    }
}

/// Every shape site of `sites` with the part of `deck` it stands in, in the order the build
/// wrote them: each master's run (its layouts' and its own), the notes master's and the
/// handout master's, then each slide's. Each master's
/// layout keys are made once.
pub fn sited_parts<'s>(
    sites: &'s Sites,
    deck: &'s Deck,
) -> impl Iterator<Item = (PartRef, &'s ShapeSite)> + 's {
    let masters = deck
        .masters
        .iter()
        .enumerate()
        .flat_map(move |(m, master)| {
            let layouts: Vec<String> = master
                .layouts
                .iter()
                .map(|l| layout_key(&master.key, &l.key))
                .collect();
            sites
                .run(MASTER, &master.key)
                .iter()
                .filter_map(move |site| {
                    let part = match site.part.kind {
                        MASTER => PartRef::Master(m),
                        LAYOUT => PartRef::Layout {
                            master: m,
                            layout: layouts.iter().position(|k| **k == *site.part.key)?,
                        },
                        _ => return None,
                    };
                    Some((part, site))
                })
        });
    let slides = sites
        .parts
        .units
        .iter()
        .enumerate()
        .flat_map(|(s, run)| run.iter().map(move |site| (PartRef::Slide(s), site)));
    let page_masters = [
        (PartRef::NotesMaster, NOTES_MASTER, NOTES_MASTER_KEY),
        (PartRef::HandoutMaster, HANDOUT_MASTER, HANDOUT_MASTER_KEY),
    ]
    .into_iter()
    .flat_map(move |(part, kind, key)| sites.run(kind, key).iter().map(move |site| (part, site)));
    masters.chain(page_masters).chain(slides)
}

/// The unit key of the slide layout `layout` of the master `master` of `deck`.
fn layout_of(deck: &Deck, master: usize, layout: usize) -> Option<String> {
    let m = deck.masters.get(master)?;
    Some(layout_key(&m.key, &m.layouts.get(layout)?.key))
}

/// The masters' runs of a build and the parts outside the slides they are held under.
#[derive(Debug, Clone)]
pub(super) struct Outside {
    runs: Vec<Arc<[ShapeSite]>>,
    parts: Arc<BTreeMap<PartId, Arc<[ShapeSite]>>>,
}

impl Outside {
    /// The parts outside the slides of the masters `masters`, whose runs this build made are
    /// `runs`, one each: each master's run under the master and under each of its layouts, a
    /// part named twice under its first run. Taken from `before`, the last build's, while every
    /// master's run is the one the last build held: a run kept is the same run, and an empty
    /// run is held under no part.
    pub(super) fn of(
        masters: &[Master],
        runs: Vec<Arc<[ShapeSite]>>,
        before: Option<&Outside>,
    ) -> Outside {
        let same = |a: &Arc<[ShapeSite]>, b: &Arc<[ShapeSite]>| {
            Arc::ptr_eq(a, b) || (a.is_empty() && b.is_empty())
        };
        if let Some(before) = before
            && before.runs.len() == runs.len()
            && before.runs.iter().zip(&runs).all(|(a, b)| same(a, b))
        {
            return Outside {
                runs,
                parts: Arc::clone(&before.parts),
            };
        }
        let mut parts = BTreeMap::new();
        for (master, run) in masters.iter().zip(&runs) {
            if run.is_empty() {
                continue;
            }
            parts
                .entry(PartId::new(MASTER, &master.key))
                .or_insert_with(|| Arc::clone(run));
            for layout in &master.layouts {
                parts
                    .entry(layout_id(&master.key, &layout.key))
                    .or_insert_with(|| Arc::clone(run));
            }
        }
        Outside {
            runs,
            parts: Arc::new(parts),
        }
    }

    /// Puts `run` in place of the run of the master at `index`, under every part that holds it.
    pub(super) fn rerun(&mut self, index: usize, run: &Arc<[ShapeSite]>) {
        if let Some(held) = self.runs.get_mut(index) {
            let was = std::mem::replace(held, Arc::clone(run));
            put_run(&mut self.parts, &was, run);
        }
    }

    /// The parts outside the slides, by part.
    pub(super) fn parts(&self) -> &Arc<BTreeMap<PartId, Arc<[ShapeSite]>>> {
        &self.parts
    }
}

/// Puts `now` in place of `was` under every part of `parts` that holds it.
pub(super) fn put_run(
    parts: &mut Arc<BTreeMap<PartId, Arc<[ShapeSite]>>>,
    was: &Arc<[ShapeSite]>,
    now: &Arc<[ShapeSite]>,
) {
    if was.is_empty() {
        return;
    }
    for run in Arc::make_mut(parts).values_mut() {
        if Arc::ptr_eq(run, was) {
            *run = Arc::clone(now);
        }
    }
}
