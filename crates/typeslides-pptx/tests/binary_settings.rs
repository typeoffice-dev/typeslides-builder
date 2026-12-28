//! What a binary presentation is set to beside what it shows, compared with the package
//! PowerPoint 16.114 makes of the same file.

use crate::binary::{conversions, part, start_tag};

/// The element `tag` of `xml` with what it holds, empty without one.
fn element<'a>(xml: &'a str, tag: &str) -> &'a str {
    let Some(head) = start_tag(xml, &format!("<{tag}")) else {
        return "";
    };
    let (before, rest) = xml.split_once(head).expect("the element");
    let end = format!("</{tag}>");
    let held = match rest.find(&end) {
        Some(at) if !head.ends_with("/>") => at + end.len(),
        _ => 0,
    };
    &xml[before.len()..before.len() + head.len() + held]
}

/// What `ppt/viewProps.xml` states of each of `views`, a list of no guides like none.
fn views(zip: &[u8], views: &[&str]) -> Vec<String> {
    let xml = part(zip, "ppt/viewProps.xml");
    let stated = |view: &&str| element(&xml, view).replace("<p:guideLst/>", "");
    views.iter().map(stated).collect()
}

#[test]
fn every_view_is_the_one_the_file_was_saved_with() {
    let (ours, theirs) = conversions("settings");
    let last = |zip: &[u8]| {
        let xml = part(zip, "ppt/viewProps.xml");
        let (_, last) = xml.split_once(" lastView=\"").expect("the last view");
        last.split('"').next().unwrap_or_default().to_string()
    };
    assert_eq!(last(&ours), "sldSorterView");
    assert_eq!(last(&ours), last(&theirs));
    let all = [
        "p:normalViewPr",
        "p:slideViewPr",
        "p:outlineViewPr",
        "p:notesTextViewPr",
        "p:sorterViewPr",
        "p:notesViewPr",
        "p:gridSpacing",
    ];
    assert_eq!(views(&ours, &all), views(&theirs, &all));
}

#[test]
fn the_guides_and_the_grid_are_kept() {
    // The panes and the scale of the slide are those of PowerPoint's own window, which showed it.
    for deck in [
        "numbers",
        "backgrounds",
        "bullets",
        "builds",
        "headers_footers",
        "slide_master",
        "with_textbox",
        "54880_chinese",
    ] {
        let (ours, theirs) = conversions(deck);
        let kept = |zip: &[u8]| {
            let mut kept = views(zip, &["p:notesTextViewPr", "p:gridSpacing"]);
            let slides = views(zip, &["p:slideViewPr"]).concat();
            kept.push(element(&slides, "p:guideLst").to_string());
            kept.extend(start_tag(&slides, "<p:cSldViewPr").map(str::to_string));
            kept
        };
        assert_eq!(kept(&ours), kept(&theirs), "{deck}");
    }
}

#[test]
fn what_is_printed_is_what_the_file_says() {
    for deck in ["settings", "numbers"] {
        let (ours, theirs) = conversions(deck);
        let print = |zip: &[u8]| element(&part(zip, "ppt/presProps.xml"), "p:prnPr").to_string();
        assert!(print(&theirs).starts_with("<p:prnPr"), "{deck}");
        assert_eq!(print(&ours), print(&theirs), "{deck}");
    }
}

#[test]
fn every_page_has_the_name_a_person_gave_it() {
    let (ours, theirs) = conversions("page-names");
    let pages = [
        ("slides", "slide", 5),
        ("slideMasters", "slideMaster", 2),
        ("notesSlides", "notesSlide", 2),
        ("notesMasters", "notesMaster", 1),
    ];
    for (folder, page, count) in pages {
        for n in 1..=count {
            let name = format!("ppt/{folder}/{page}{n}.xml");
            let head = |zip: &[u8]| {
                let xml = part(zip, &name);
                start_tag(&xml, "<p:cSld").expect("the page").to_string()
            };
            assert_eq!(head(&ours), format!("<p:cSld name=\"Of &amp; {page}{n}\">"));
            assert_eq!(head(&ours), head(&theirs));
        }
    }
}
