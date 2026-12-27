//! The section list of a presentation as the deck's sections.

use std::fmt::Write as _;

use typeslides_model::deck::Section;
use typeslides_model::schema::p;

use crate::assemble::SECTION_LIST_URI;
use crate::sections::Arrangement;

/// The most slides a line names.
const NAMED: usize = 20;

/// The sections a presentation lists: their names, and the slide identifiers under each.
#[derive(Default)]
pub(super) struct Listed {
    pub(super) names: Vec<String>,
    pub(super) entries: Vec<Vec<Option<i64>>>,
}

/// Takes the section list out of `presentation`, whose writer makes it again from the deck.
pub(super) fn take(presentation: &mut p::Presentation) -> Listed {
    let mut listed = Listed::default();
    let Some(list) = presentation.ext_lst.as_mut() else {
        return listed;
    };
    let of_sections = |ext: &p::PresentationExtension| ext.uri.as_deref() == Some(SECTION_LIST_URI);
    for ext in list.ext.iter_mut().filter(|e| of_sections(e)) {
        for section in ext.section_lst.take().into_iter().flat_map(|l| l.section) {
            listed.names.push(section.name.unwrap_or_default());
            let slides = section.sld_id_lst.into_iter().flat_map(|l| l.sld_id);
            listed.entries.push(slides.map(|entry| entry.id).collect());
        }
    }
    list.ext.retain(|e| !of_sections(e));
    if list.ext.is_empty() {
        presentation.ext_lst = None;
    }
    listed
}

/// The sections of `runs`, each with its name of `names` and as many of the slides `keys` as it
/// holds.
pub(super) fn named(names: &[String], runs: &[(usize, usize)], keys: &[&str]) -> Vec<Section> {
    let mut from = 0;
    runs.iter()
        .map(|&(at, count)| {
            let slides = keys[from..from + count].iter().map(|k| (*k).to_string());
            from += count;
            Section {
                name: names[at].clone(),
                slides: slides.collect(),
            }
        })
        .collect()
}

/// What of the section list was put right to give `arranged`, one line for each kind; `key_of`
/// holds each slide's key by its place in the slide list.
pub(super) fn corrections(arranged: &Arrangement, key_of: &[&str]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut tell = |places: &[usize], what: &str| {
        if !places.is_empty() {
            lines.push(format!("the section list {what}: {}", list(places, key_of)));
        }
    };
    tell(
        &arranged.strays,
        "names no section for slides, which are put into the section of the slide before them",
    );
    tell(
        &arranged.repeated,
        "names slides more than once, and is left out with all its sections",
    );
    tell(
        &arranged.moved,
        "names slides away from the slides around them, whose section they are put into",
    );
    if arranged.reordered {
        lines.push(
            "the section list has its sections in another order than their slides, whose order \
             they are put into"
                .to_string(),
        );
    }
    if arranged.unknown > 0 {
        lines.push(format!(
            "the section list has {} entries that name no slide, which are left out",
            arranged.unknown
        ));
    }
    lines
}

/// The keys of the slides at `places`, the first [`NAMED`] of them.
fn list(places: &[usize], key_of: &[&str]) -> String {
    let mut out = String::new();
    for (n, &place) in places.iter().take(NAMED).enumerate() {
        let _ = write!(out, "{}{}", if n == 0 { "" } else { ", " }, key_of[place]);
    }
    if places.len() > NAMED {
        let _ = write!(out, " and {} more", places.len() - NAMED);
    }
    out
}
