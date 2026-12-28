//! How the windows of a program show the presentation and what it prints ([MS-PPT] 2.4.12 and
//! 2.4.21): what a person finds as it was left when the presentation is opened to be edited.
//!
//! PowerPoint 16.114 keeps these and leaves out the colours used last, the toolbars that stood
//! open, whether the guides show and whether hidden slides are printed.

use std::fmt::Write;

use super::record::{Record, kind};
use super::{DECL, NS};

/// The most guides of one view: eight of each way.
const GUIDES: usize = 16;

/// The spacing PowerPoint 16.114 gives the grid of a presentation that states none, two millimetres.
const GRID: i64 = 72_008;

/// How many units a grid is measured in make an inch, and what an inch has in EMU.
const GRID_UNITS: i64 = 589_824;
const EMU: i64 = 914_400;

/// The part of the views the list of settings `list` holds, with the grid `tag` states, the data of
/// the program tag of the list, and the view `last` ([MS-PPT] 2.13.42 `ViewTypeEnum`) the file was
/// saved in; none without a view.
pub(crate) fn views_xml(list: &Record<'_>, tag: Option<&Record<'_>>, last: u16) -> Option<String> {
    let view = |kind, instance: Option<u16>| {
        list.children()
            .find(|r| r.kind == kind && instance.is_none_or(|i| i == r.instance))
    };
    let shown = |r: &Record<'_>| r.child(kind::VIEW_INFO_ATOM).and_then(|atom| scaled(&atom));
    // What shapes snap to is one setting for the slides and the notes, which PowerPoint takes from
    // the view of the slides.
    let slides = view(kind::SLIDE_VIEW, Some(0));
    let snaps = slides.as_ref().and_then(|r| r.child(kind::SLIDE_VIEW_ATOM));
    let page = |r: Record<'_>| {
        let own = r.child(kind::SLIDE_VIEW_ATOM);
        Some(page_view(&r, snaps.as_ref().or(own.as_ref()), &shown(&r)?))
    };
    let plain = |r: Record<'_>| shown(&r);
    let normal = view(kind::NORMAL_VIEW, None)
        .and_then(|r| r.child(kind::NORMAL_VIEW_ATOM))
        .and_then(|atom| panes(&atom));
    let views = [
        ("slideViewPr", slides.and_then(page)),
        (
            "outlineViewPr",
            view(kind::OUTLINE_VIEW, None).and_then(plain),
        ),
        (
            "notesTextViewPr",
            view(kind::NOTES_TEXT_VIEW, None).and_then(plain),
        ),
        (
            "sorterViewPr",
            view(kind::SORTER_VIEW, None).and_then(plain),
        ),
        (
            "notesViewPr",
            view(kind::SLIDE_VIEW, Some(1)).and_then(page),
        ),
    ];
    let grid = tag
        .and_then(|tag| tag.held().find(|r| r.kind == kind::GRID_SPACING_10_ATOM))
        .and_then(|atom| atom.i32(0))
        .filter(|spacing| *spacing > 0);
    let mut out = normal.unwrap_or_default();
    for (name, view) in views {
        if let Some(view) = view {
            let _ = write!(out, "<p:{name}>{view}</p:{name}>");
        }
    }
    if out.is_empty() && grid.is_none() {
        return None;
    }
    let grid = grid.map_or(GRID, |spacing| {
        (i64::from(spacing) * EMU + GRID_UNITS / 2) / GRID_UNITS
    });
    Some(format!(
        "{DECL}<p:viewPr {NS}{}>{out}<p:gridSpacing cx=\"{grid}\" cy=\"{grid}\"/></p:viewPr>",
        last_view(last)
    ))
}

/// The attribute that names the view of type `last`; none for the slide, which is the default.
fn last_view(last: u16) -> &'static str {
    match last {
        8 => " lastView=\"sldSorterView\"",
        _ => "",
    }
}

/// The panes of the view `atom` describes: how wide the one at the side is and how high the one with
/// the slide.
fn panes(atom: &Record<'_>) -> Option<String> {
    let part = |at: usize| {
        let (of, whole) = (i64::from(atom.i32(at)?), i64::from(atom.i32(at + 4)?).abs());
        let part = (of.abs() * 100_000 + whole / 2).checked_div(whole)?;
        Some(part.min(100_000))
    };
    let (left, top) = (part(0)?, part(8)?);
    let byte = |at: usize| atom.data.get(at).copied().unwrap_or(0);
    let mut out = String::from("<p:normalViewPr");
    for (name, state) in [("vertBarState", byte(16)), ("horzBarState", byte(17))] {
        let state = match state {
            0 => "minimized",
            2 => "maximized",
            _ => continue,
        };
        let _ = write!(out, " {name}=\"{state}\"");
    }
    if byte(19) & 2 != 0 {
        out.push_str(" snapVertSplitter=\"1\"");
    }
    if byte(18) == 1 {
        out.push_str(" preferSingleView=\"1\"");
    }
    let _ = write!(
        out,
        "><p:restoredLeft sz=\"{left}\"/><p:restoredTop sz=\"{top}\"/></p:normalViewPr>"
    );
    Some(out)
}

/// How large a view shows what it shows and where it begins, as `atom` states it.
fn scaled(atom: &Record<'_>) -> Option<String> {
    let number = |at: usize| atom.i32(at);
    let ratio = |at: usize| Some((number(at)?, number(at + 4)?)).filter(|(n, d)| *n > 0 && *d > 0);
    let (across, down) = (ratio(0)?, ratio(8)?);
    let (x, y) = (number(40)?, number(44)?);
    let fitted = if atom.data.get(48) == Some(&1) {
        " varScale=\"1\""
    } else {
        ""
    };
    Some(format!(
        "<p:cViewPr{fitted}><p:scale><a:sx n=\"{}\" d=\"{}\"/><a:sy n=\"{}\" d=\"{}\"/></p:scale><p:origin x=\"{x}\" y=\"{y}\"/></p:cViewPr>",
        across.0, across.1, down.0, down.1
    ))
}

/// The view `r` of slides or notes, shown as `shown`: what shapes snap to, as `snaps` states it, and
/// the guides.
fn page_view(r: &Record<'_>, snaps: Option<&Record<'_>>, shown: &str) -> String {
    let snaps = |at: usize| snaps.and_then(|atom| atom.data.get(at)).copied();
    let mut out = String::from("<p:cSldViewPr");
    if snaps(1) == Some(0) {
        out.push_str(" snapToGrid=\"0\"");
    }
    if snaps(2) == Some(1) {
        out.push_str(" snapToObjects=\"1\"");
    }
    let _ = write!(out, ">{shown}");
    let mut guides = String::new();
    let stated = r.children().filter(|r| r.kind == kind::GUIDE_ATOM);
    for guide in stated.take(GUIDES) {
        let (Some(way), Some(at)) = (guide.u32(0), guide.i32(4)) else {
            continue;
        };
        let way = if way == 0 { " orient=\"horz\"" } else { "" };
        let _ = write!(guides, "<p:guide{way} pos=\"{at}\"/>");
    }
    if !guides.is_empty() {
        let _ = write!(out, "<p:guideLst>{guides}</p:guideLst>");
    }
    out.push_str("</p:cSldViewPr>");
    out
}

/// The `p:prnPr` of the settings `r`: what is printed, in which colours, fitted to the paper and
/// framed or not.
pub(crate) fn print_xml(r: &Record<'_>) -> String {
    let byte = |at: usize| r.data.get(at).copied();
    let mut out = String::from("<p:prnPr");
    let what = match byte(0) {
        Some(2) => "handouts2",
        Some(3) => "handouts3",
        Some(4) => "handouts6",
        Some(5) => "notes",
        Some(6) => "outline",
        Some(7) => "handouts4",
        Some(8) => "handouts9",
        Some(9) => "handouts1",
        // The steps of animations as pages of their own are the slides.
        _ => "",
    };
    let colors = match byte(1) {
        Some(0) => "bw",
        Some(1) => "gray",
        _ => "",
    };
    for (name, value) in [("prnWhat", what), ("clrMode", colors)] {
        if !value.is_empty() {
            let _ = write!(out, " {name}=\"{value}\"");
        }
    }
    for (name, at) in [("scaleToFitPaper", 3), ("frameSlides", 4)] {
        if byte(at) == Some(1) {
            let _ = write!(out, " {name}=\"1\"");
        }
    }
    out.push_str("/>");
    out
}

#[cfg(test)]
mod tests;
