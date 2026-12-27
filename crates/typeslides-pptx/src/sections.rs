//! The sections of a presentation: which slides stand in each, whatever its section list says.
//!
//! [MS-PPTX] 2.3.3.24 to 2.3.3.27 let a section name any slide identifiers: a slide may stand
//! in no section or in several, an entry may name no slide, and the entries may stand in
//! another order than the slide list. A deck holds every slide in exactly one section, the
//! sections' slides following each other in the deck's order, so what a list says beyond that
//! is settled here, for every reader of a package's slides alike, as PowerPoint 16.114 settles
//! it when it opens such a presentation (`testing/powerpoint-probes/sections`).

use std::collections::HashMap;

/// The slides of a presentation, in the order of its slide list, cut into its sections.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Arrangement {
    /// Each section by its place in the section list, with how many slides it holds, in the
    /// order the sections follow each other in the deck; empty for a presentation without
    /// sections.
    pub(crate) runs: Vec<(usize, usize)>,
    /// The slides no section names, by their places in the slide list.
    pub(crate) strays: Vec<usize>,
    /// The slides that stand in another section than the one that names them, by their places in
    /// the slide list.
    pub(crate) moved: Vec<usize>,
    /// The slides more than one entry names, by their places in the slide list; with one, the
    /// presentation has no sections.
    pub(crate) repeated: Vec<usize>,
    /// How many entries name no slide.
    pub(crate) unknown: usize,
    /// Whether the sections follow each other in another order than the list gives them.
    pub(crate) reordered: bool,
}

/// The slides with the identifiers `ids`, in the order of the slide list, cut into sections by
/// the identifiers each section of `sections` lists.
///
/// The slide list's order stands. A section begins at its first slide there; every slide after
/// it that begins no other section stands in it too, whether the list names it elsewhere or
/// nowhere. A first slide no section names begins the first section of the list. A section no
/// slide begins holds none and stays before the section after it in the section list, or last
/// when no section after it holds a slide. A list that
/// names one slide twice is no section list: PowerPoint repairs the presentation by taking all
/// its sections out, and keeps every slide.
pub(crate) fn arrange(ids: &[Option<i64>], sections: &[Vec<Option<i64>>]) -> Arrangement {
    let mut arranged = Arrangement::default();
    if sections.is_empty() {
        return arranged;
    }
    let mut place_of: HashMap<i64, usize> = HashMap::with_capacity(ids.len());
    for (place, id) in ids.iter().enumerate() {
        if let Some(id) = id {
            place_of.entry(*id).or_insert(place);
        }
    }
    let mut section_of: Vec<Option<usize>> = vec![None; ids.len()];
    let mut repeats = vec![false; ids.len()];
    for (at, entries) in sections.iter().enumerate() {
        for id in entries {
            match id.and_then(|id| place_of.get(&id)) {
                None => arranged.unknown += 1,
                Some(&place) if section_of[place].is_some() => repeats[place] = true,
                Some(&place) => section_of[place] = Some(at),
            }
        }
    }
    arranged.repeated = (0..ids.len()).filter(|&place| repeats[place]).collect();
    if !arranged.repeated.is_empty() {
        return arranged;
    }
    let strays = (0..ids.len()).filter(|&place| section_of[place].is_none());
    arranged.strays = strays.collect();

    // Where each section with slides begins, in the order they begin.
    let mut begun = vec![false; sections.len()];
    let mut begins: Vec<(usize, usize)> = Vec::new();
    for (place, named) in section_of.iter().enumerate() {
        let at = match named {
            Some(at) => *at,
            None if begins.is_empty() => 0,
            None => continue,
        };
        if !begun[at] {
            begun[at] = true;
            begins.push((at, place));
        }
    }
    let ends = begins.iter().skip(1).map(|(_, from)| *from);
    for (&(at, from), to) in begins.iter().zip(ends.chain([ids.len()])) {
        let elsewhere = (from..to).filter(|&place| section_of[place].is_some_and(|s| s != at));
        arranged.moved.extend(elsewhere);
        arranged.runs.push((at, to - from));
    }
    arranged.reordered = !begins.is_sorted();
    with_empty_sections(&mut arranged.runs, &begun);
    arranged
}

/// Puts the sections no slide begins into `runs`, each before the section after it in the
/// section list, and those behind the last section with slides at the end.
fn with_empty_sections(runs: &mut Vec<(usize, usize)>, begun: &[bool]) {
    let empties_before = |at: usize| {
        let first = begun[..at]
            .iter()
            .rposition(|&b| b)
            .map_or(0, |last| last + 1);
        (first..at).map(|empty| (empty, 0))
    };
    let held = std::mem::take(runs);
    for (at, count) in held {
        runs.extend(empties_before(at));
        runs.push((at, count));
    }
    runs.extend(empties_before(begun.len()));
}

#[cfg(test)]
mod tests;
