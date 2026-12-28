//! What a binary presentation says of itself and is set to beside what it shows, compared with the package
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

/// What stands in the first element `tag` of `xml`, empty without one.
fn content<'a>(xml: &'a str, tag: &str) -> &'a str {
    let whole = element(xml, tag);
    let (_, held) = whole.split_once('>').unwrap_or_default();
    held.strip_suffix(&format!("</{tag}>")).unwrap_or_default()
}

/// Every start tag of `xml` that begins with one of `starts`.
fn start_tags(xml: &str, starts: &[&str]) -> Vec<String> {
    let tags = xml.split('<').skip(1);
    tags.filter_map(|rest| rest.split_once('>'))
        .filter(|(tag, _)| starts.iter().any(|start| tag.starts_with(start)))
        .map(|(tag, _)| tag.trim_end_matches('/').to_string())
        .collect()
}

#[test]
fn a_deck_says_of_itself_what_its_file_does() {
    let (ours, theirs) = conversions("settings");
    let said = |zip: &[u8]| {
        let core = part(zip, "docProps/core.xml");
        let app = part(zip, "docProps/app.xml");
        let of = |xml: &str, tags: &[&str]| -> Vec<String> {
            // The end of a line, which XML reads as one character in either form.
            let held = |tag: &&str| content(xml, tag).replace("\r\n", "\n");
            tags.iter().map(held).collect()
        };
        [
            of(
                &core,
                &[
                    "dc:title",
                    "dc:subject",
                    "cp:keywords",
                    "dc:description",
                    "dcterms:created",
                    "cp:category",
                    "cp:contentStatus",
                ],
            ),
            of(&app, &["Manager", "Company", "HyperlinkBase"]),
            vec![content(&part(zip, "docProps/custom.xml"), "Properties").to_string()],
        ]
        .concat()
    };
    assert_eq!(said(&ours)[0], "Settings &amp; more \u{c81c}\u{baa9}");
    assert_eq!(said(&ours), said(&theirs));
}

#[test]
fn a_deck_keeps_its_title_and_the_properties_its_user_named() {
    let mut named = 0;
    for deck in [
        "backgrounds",
        "bullets",
        "headers_footers",
        "numbers",
        "ppt_with_png",
        "slide_master",
        "text_shapes",
        "with_textbox",
        "54880_chinese",
        "Single_Coloured_Page_With_Fonts_and_Alignments",
    ] {
        let (ours, theirs) = conversions(deck);
        let core = |zip: &[u8]| {
            let xml = part(zip, "docProps/core.xml");
            // PowerPoint writes a moment not stated as the first one it can.
            let created = content(&xml, "dcterms:created").replace("1601-01-01T00:00:00Z", "");
            [content(&xml, "dc:title").to_string(), created]
        };
        assert_eq!(core(&ours), core(&theirs), "{deck}");
        let custom =
            |zip: &[u8]| content(&part(zip, "docProps/custom.xml"), "Properties").to_string();
        assert_eq!(custom(&ours), custom(&theirs), "{deck}");
        named += usize::from(!custom(&ours).is_empty());
    }
    assert!(named >= 5, "{named} decks with properties of their users");
}

#[test]
fn every_shape_keeps_its_locks_and_its_mode_in_black_and_white() {
    let (ours, theirs) = conversions("settings");
    for n in 1..=5 {
        let name = format!("ppt/slides/slide{n}.xml");
        let stated = |zip: &[u8]| {
            let xml = part(zip, &name);
            let mut out = Vec::new();
            for shape in xml.split("<p:cNvPr ").skip(2) {
                let mut locks = start_tags(
                    shape,
                    &["a:spLocks", "a:picLocks", "a:cxnSpLocks", "a:grpSpLocks"],
                )
                .concat();
                // Locks of arrowheads and of the kind of shape, which the older format cannot state.
                for own in [" noChangeArrowheads=\"1\"", " noChangeShapeType=\"1\""] {
                    locks = locks.replace(own, "");
                }
                // PowerPoint states the automatic mode, which is that of a shape without one.
                let mode = start_tags(shape, &["p:spPr", "p:grpSpPr"]).concat();
                let mode = mode.replace(" bwMode=\"auto\"", "");
                out.push((
                    locks.split_once(' ').map(|(_, locks)| locks.to_string()),
                    mode,
                ));
            }
            out
        };
        assert_eq!(stated(&ours), stated(&theirs), "{name}");
        let ground = |zip: &[u8]| start_tags(&part(zip, &name), &["p:bg ", "p:bg>"]);
        assert_eq!(ground(&ours), ground(&theirs), "{name}");
    }
}

#[test]
fn a_placeholder_stays_out_of_groups_and_the_picture_of_the_slide_as_it_states() {
    let (ours, theirs) = conversions("headers_footers");
    let locks = |zip: &[u8]| -> Vec<String> {
        let xml = part(zip, "ppt/notesMasters/notesMaster1.xml");
        start_tags(&xml, &["a:spLocks"])
            .iter()
            .map(|locks| locks.replace(" noChangeArrowheads=\"1\"", ""))
            .collect()
    };
    assert_eq!(locks(&ours).len(), 6);
    assert_eq!(locks(&ours), locks(&theirs));
    let picture = "a:spLocks noRot=\"1\" noTextEdit=\"1\"";
    assert!(locks(&ours).iter().any(|locks| locks == picture));
}

#[test]
fn the_tags_of_the_presentation_and_of_a_page_are_kept() {
    let (ours, theirs) = conversions("settings");
    for (page, tags) in [("presentation", 2), ("slides/slide5", 1)] {
        let stated = |zip: &[u8]| {
            let id = start_tags(&part(zip, &format!("ppt/{page}.xml")), &["p:tags "]).concat();
            let id = id.split('"').nth(1).expect("the tags").to_string();
            let (folder, file) = page.rsplit_once('/').unwrap_or(("", page));
            let rels = part(
                zip,
                &format!("ppt/{folder}/_rels/{file}.xml.rels").replace("//", "/"),
            );
            let rel = start_tags(&rels, &["Relationship "])
                .into_iter()
                .find(|rel| rel.contains(&format!("Id=\"{id}\"")))
                .expect("the relationship");
            let target = rel.split_once("Target=\"").expect("its target").1;
            let target = target.split('"').next().unwrap_or_default();
            let target = target.trim_start_matches("../");
            start_tags(&part(zip, &format!("ppt/{target}")), &["p:tag "])
        };
        assert_eq!(stated(&ours).len(), tags, "{page}");
        assert_eq!(stated(&ours), stated(&theirs), "{page}");
    }
}

#[test]
fn the_masters_name_what_their_pages_do_not_show_and_notes_have_headers_and_footers() {
    let (ours, theirs) = conversions("headers_footers");
    let shown = |zip: &[u8], name: &str| {
        let xml = part(zip, name);
        let settings = start_tag(&xml, "<p:hf").map(str::to_string);
        let mut held: Vec<String> = xml
            .split("<p:ph ")
            .skip(1)
            .filter_map(|rest| {
                let kind = rest.split_once("type=\"")?.1.split('"').next()?;
                let text = rest.split("</p:sp>").next()?;
                let text: String = text
                    .split("<a:t>")
                    .skip(1)
                    .map(|t| t.split('<').next().unwrap_or(""))
                    .collect();
                Some(match kind {
                    "hdr" | "ftr" => format!("{kind} {text}"),
                    _ => kind.to_string(),
                })
            })
            .collect();
        held.sort();
        (settings, held)
    };
    for name in [
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/notesMasters/notesMaster1.xml",
        "ppt/handoutMasters/handoutMaster1.xml",
        "ppt/notesSlides/notesSlide1.xml",
        "ppt/notesSlides/notesSlide2.xml",
    ] {
        assert_eq!(shown(&ours, name), shown(&theirs, name), "{name}");
    }
}

#[test]
fn a_master_states_which_headers_and_footers_its_pages_show() {
    let (ours, theirs) = conversions("settings");
    for name in [
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/notesMasters/notesMaster1.xml",
    ] {
        let stated = |zip: &[u8]| start_tags(&part(zip, name), &["p:hf"]);
        assert_eq!(stated(&ours).len(), 1, "{name}");
        assert_eq!(stated(&ours), stated(&theirs), "{name}");
    }
}
