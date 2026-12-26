//! How a presentation is shown ([MS-PPT] 2.6): the settings of the show and the named shows.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use super::record::{Record, kind};
use super::text::TextColor;
use super::xml::{Colors, Context, esc};

/// The settings of the show, bit by bit.
const TIMINGS: u32 = 1;
const NO_ANIMATION: u32 = 1 << 1;
const SLIDE_RANGE: u32 = 1 << 2;
const NAMED_SHOW: u32 = 1 << 3;
const BROWSED: u32 = 1 << 4;
const KIOSK: u32 = 1 << 5;
const NO_NARRATION: u32 = 1 << 6;
const LOOPED: u32 = 1 << 7;
const NO_SCROLL_BAR: u32 = 1 << 8;

/// A named show: its name and the identifiers of its slides in the order shown.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NamedShow {
    pub name: String,
    pub slides: Vec<u32>,
}

/// The named shows of the presentation; a show's number is its place among them.
#[derive(Debug, Default)]
pub(crate) struct NamedShows {
    list: Vec<NamedShow>,
    /// The first show of each name.
    by_name: HashMap<String, usize>,
}

impl FromIterator<NamedShow> for NamedShows {
    fn from_iter<T: IntoIterator<Item = NamedShow>>(shows: T) -> NamedShows {
        let list: Vec<NamedShow> = shows.into_iter().collect();
        let mut by_name = HashMap::new();
        for (number, show) in list.iter().enumerate() {
            by_name.entry(show.name.clone()).or_insert(number);
        }
        NamedShows { list, by_name }
    }
}

impl NamedShows {
    /// The shows the document `doc` lists.
    pub fn read(doc: &Record<'_>) -> NamedShows {
        doc.child(kind::NAMED_SHOWS)
            .into_iter()
            .flat_map(|list| list.children())
            .filter(|r| r.kind == kind::NAMED_SHOW)
            .filter_map(|show| {
                Some(NamedShow {
                    name: show.child(kind::CSTRING)?.string(),
                    slides: show
                        .child(kind::NAMED_SHOW_SLIDES)
                        .map(|r| {
                            let (ids, _) = r.data.as_chunks::<4>();
                            ids.iter().map(|id| u32::from_le_bytes(*id)).collect()
                        })
                        .unwrap_or_default(),
                })
            })
            .collect()
    }

    /// The number of the show `name`.
    pub fn number(&self, name: &str) -> Option<usize> {
        self.by_name.get(name).copied()
    }

    /// The `p:custShowLst`, where the slides have the relationships `rels` by their identifiers; a
    /// slide the presentation does not hold is left out. It ends early past the cap of `cx`, which
    /// remembers it.
    pub fn xml(&self, rels: &BTreeMap<u32, String>, cx: &Context<'_>) -> String {
        if self.list.is_empty() {
            return String::new();
        }
        let mut out = String::from("<p:custShowLst>");
        for (id, show) in self.list.iter().enumerate() {
            if cx.over(out.len()) {
                break;
            }
            let _ = write!(
                out,
                "<p:custShow name=\"{}\" id=\"{id}\"><p:sldLst>",
                esc(&show.name)
            );
            for slide in show.slides.iter().filter_map(|id| rels.get(id)) {
                if cx.over(out.len()) {
                    return out;
                }
                let _ = write!(out, "<p:sld r:id=\"{slide}\"/>");
            }
            out.push_str("</p:sldLst></p:custShow>");
        }
        out.push_str("</p:custShowLst>");
        out
    }
}

/// The `p:showPr` of the settings `r`, among the named shows `shows`.
pub(crate) fn settings_xml(
    r: &Record<'_>,
    shows: &NamedShows,
    colors: &Colors<'_>,
) -> Option<String> {
    let flags = u32::from(r.u16(76)?);
    let on = |bit: u32| flags & bit != 0;
    let mut out = String::from("<p:showPr");
    if on(LOOPED) {
        out.push_str(" loop=\"1\"");
    }
    if !on(NO_NARRATION) {
        out.push_str(" showNarration=\"1\"");
    }
    if on(NO_ANIMATION) {
        out.push_str(" showAnimation=\"0\"");
    }
    if !on(TIMINGS) {
        out.push_str(" useTimings=\"0\"");
    }
    out.push('>');
    if on(KIOSK) {
        let restart = r.i32(4).unwrap_or(0).max(0);
        let _ = write!(out, "<p:kiosk restart=\"{restart}\"/>");
    } else if on(BROWSED) {
        out.push_str(if on(NO_SCROLL_BAR) {
            "<p:browse showScrollbar=\"0\"/>"
        } else {
            "<p:browse/>"
        });
    } else {
        out.push_str("<p:present/>");
    }
    if on(SLIDE_RANGE) {
        let (from, to) = (r.u16(8)?, r.u16(10)?);
        let _ = write!(out, "<p:sldRg st=\"{from}\" end=\"{to}\"/>");
    } else if on(NAMED_SHOW) {
        let (units, _) = r.data.get(12..76)?.as_chunks::<2>();
        let name = units
            .iter()
            .map(|u| u16::from_le_bytes(*u))
            .take_while(|u| *u != 0);
        let name = String::from_utf16_lossy(&name.collect::<Vec<_>>());
        match shows.number(&name) {
            Some(id) => {
                let _ = write!(out, "<p:custShow id=\"{id}\"/>");
            }
            None => out.push_str("<p:sldAll/>"),
        }
    } else {
        out.push_str("<p:sldAll/>");
    }
    // The pen's colour: three components, or a place of the colour scheme.
    if let Some(pen) = TextColor::read(r.data) {
        let _ = write!(out, "<p:penClr>{}</p:penClr>", colors.text_color(pen));
    }
    out.push_str("</p:showPr>");
    Some(out)
}

#[cfg(test)]
mod tests;
