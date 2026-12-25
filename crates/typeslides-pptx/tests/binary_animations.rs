//! The animations of a binary presentation: the timeline of every page is the one PowerPoint 16.114
//! writes when it opens the same file and saves it as a package.

use std::collections::BTreeMap;

use crate::binary::{conversions, part};

/// The `p:timing` of the slide `xml`, empty when it has none.
fn timing(xml: &str) -> &str {
    let Some(at) = xml.find("<p:timing>") else {
        return "";
    };
    let end = xml.find("</p:timing>").expect("its end");
    &xml[at..end]
}

/// The timeline of the page `xml` with each shape named where its number stands: PowerPoint numbers
/// the shapes of a page anew.
fn timeline(xml: &str) -> String {
    let names: BTreeMap<&str, &str> = xml
        .split("<p:cNvPr id=\"")
        .skip(1)
        .filter_map(|rest| {
            let (id, rest) = rest.split_once("\" name=\"")?;
            Some((id, rest.split('"').next()?))
        })
        .collect();
    let mut pieces = timing(xml).split("spid=\"");
    let mut out = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        let (id, rest) = piece.split_once('"').expect("the end of the number");
        let name = names.get(id).unwrap_or(&"no shape");
        out.push_str(&format!("spid=\"{name}\"{rest}"));
    }
    out
}

/// The first place `ours` differs from `theirs`, with what stands around it.
fn difference(ours: &str, theirs: &str) -> Option<String> {
    let at = ours
        .bytes()
        .zip(theirs.bytes())
        .position(|(a, b)| a != b)
        .or((ours.len() != theirs.len()).then_some(ours.len().min(theirs.len())))?;
    let around = |s: &str| {
        let bytes = &s.as_bytes()[at.saturating_sub(120)..(at + 120).min(s.len())];
        String::from_utf8_lossy(bytes).into_owned()
    };
    Some(format!(
        "ours: {}\ntheirs: {}",
        around(ours),
        around(theirs)
    ))
}

/// Compares the timeline of each of the `slides` pages of the deck `name` with PowerPoint's, of which
/// `idle` is left aside, and gives how many pages have one.
fn compare(name: &str, slides: usize, idle: impl Fn(String) -> String) -> usize {
    let (ours, theirs) = conversions(name);
    let mut animated = 0;
    for slide in 1..=slides {
        let page = format!("ppt/slides/slide{slide}.xml");
        let (ours, theirs) = (part(&ours, &page), part(&theirs, &page));
        assert!(!theirs.is_empty(), "{name}: {page}");
        let (ours, theirs) = (timeline(&ours), idle(timeline(&theirs)));
        animated += usize::from(!theirs.is_empty());
        if let Some(difference) = difference(&ours, &theirs) {
            panic!("{name}: {page}\n{difference}");
        }
    }
    animated
}

#[test]
fn every_page_has_the_timeline_powerpoint_gives_it() {
    for (name, slides) in [("emphases", 29), ("targets", 10), ("builds", 42)] {
        let animated = compare(name, slides, |timeline| timeline);
        assert!(animated > 2, "{name}: {animated} pages with a timeline");
    }
}

/// The timeline without the animation of no attribute that PowerPoint gives a random effect.
fn without_idle(timeline: String) -> String {
    let Some((before, rest)) = timeline.split_once("<p:anim to=\"\"") else {
        return timeline;
    };
    let (_, after) = rest.split_once("</p:anim>").expect("its end");
    format!("{before}{after}")
}

#[test]
fn the_animations_of_versions_before_2002_become_the_timeline_powerpoint_makes_of_them() {
    for (name, animated) in [
        ("older-effects", 51),
        ("older-moves", 49),
        ("older-texts", 49),
    ] {
        assert_eq!(compare(name, 52, without_idle), animated, "{name}");
    }
}
