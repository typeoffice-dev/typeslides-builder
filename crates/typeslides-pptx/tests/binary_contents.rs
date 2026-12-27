//! What a binary presentation holds beside its shapes and texts (transitions, sounds, comments,
//! custom shows, the settings of the show, actions, objects of other programs), compared with the
//! package PowerPoint 16.114 makes of the same file.

use std::io::{Cursor, Read};

use crate::binary::{conversions, part};

/// The bytes of the part `name` of the package `zip`, empty when it has none.
fn bytes(zip: &[u8], name: &str) -> Vec<u8> {
    let mut package = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut out = Vec::new();
    if let Ok(mut file) = package.by_name(name) {
        file.read_to_end(&mut out).unwrap();
    }
    out
}

/// What the relationship `id` of the part `name` leads to: a part of the package by its name, one
/// with data of its own by their length, and what stands outside by its address.
fn target(zip: &[u8], name: &str, id: &str) -> String {
    let (folder, file) = name.rsplit_once('/').expect("a folder");
    let rels = part(zip, &format!("{folder}/_rels/{file}.rels"));
    let entry = rels
        .split("<Relationship ")
        .find(|r| r.contains(&format!("Id=\"{id}\"")))
        .unwrap_or_else(|| panic!("{name} has no relationship {id}"));
    let value = |attribute: &str| {
        let (_, rest) = entry.split_once(&format!("{attribute}=\""))?;
        rest.split('"').next()
    };
    let to = value("Target").expect("its target");
    if value("TargetMode") == Some("External") {
        return format!("outside {to}");
    }
    let to = match to.strip_prefix("../") {
        Some(to) => format!("ppt/{to}"),
        None => format!("{folder}/{to}"),
    };
    if to.ends_with(".xml") {
        return to;
    }
    let data = bytes(zip, &to);
    assert!(!data.is_empty(), "{name}: {to}");
    format!("{} bytes", data.len())
}

/// `xml` of the part `name` with what its relationships lead to in place of their identifiers.
pub(crate) fn resolved(zip: &[u8], name: &str, xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(at) = ["r:id=\"", "r:embed=\"", "r:link=\""]
        .iter()
        .filter_map(|a| Some(rest.find(a)? + a.len()))
        .min()
    {
        let end = at + rest[at..].find('"').expect("the end of the attribute");
        out.push_str(&rest[..at]);
        match &rest[at..end] {
            "" => {}
            id => out.push_str(&target(zip, name, id)),
        }
        rest = &rest[end..];
    }
    out + rest
}

/// The first element `tag` of `xml`, empty when there is none.
fn element<'a>(xml: &'a str, tag: &str) -> &'a str {
    let Some(at) = xml
        .match_indices(&format!("<{tag}"))
        .map(|(at, _)| at)
        .find(|at| xml[at + tag.len() + 1..].starts_with([' ', '>', '/']))
    else {
        return "";
    };
    let rest = &xml[at..];
    let start = rest.find('>').expect("the end of the tag");
    if rest[..start].ends_with('/') {
        return &rest[..=start];
    }
    let close = format!("</{tag}>");
    &rest[..rest.find(&close).expect("its end") + close.len()]
}

/// What a transition or its effect leaves out when it is the value of the schema.
const DEFAULTS: [(&str, &str); 14] = [
    ("p:transition", " spd=\"fast\""),
    ("p:blinds", " dir=\"horz\""),
    ("p:checker", " dir=\"horz\""),
    ("p:comb", " dir=\"horz\""),
    ("p:randomBar", " dir=\"horz\""),
    ("p:cover", " dir=\"l\""),
    ("p:pull", " dir=\"l\""),
    ("p:push", " dir=\"l\""),
    ("p:wipe", " dir=\"l\""),
    ("p:strips", " dir=\"lu\""),
    ("p:zoom", " dir=\"out\""),
    ("p:split", " orient=\"horz\""),
    ("p:split", " dir=\"out\""),
    ("p:wheel", " spokes=\"4\""),
];

/// `element` with an element that holds nothing written in the short form, and without the
/// values that go without saying.
fn short(element: &str) -> String {
    let mut out = element.to_string();
    for tag in [
        "a:hlinkClick",
        "a:hlinkHover",
        "a:hlinkMouseOver",
        "p:transition",
    ] {
        out = out.replace(&format!("></{tag}>"), "/>");
    }
    for (tag, value) in DEFAULTS {
        let start = format!("<{tag}");
        let mut pieces = out.split(&start);
        let mut kept = pieces.next().unwrap_or_default().to_string();
        for piece in pieces {
            let (attributes, rest) = piece.split_once('>').expect("the end of the tag");
            kept.push_str(&format!("{start}{}>{rest}", attributes.replace(value, "")));
        }
        out = kept;
    }
    out
}

fn slide(n: usize) -> String {
    format!("ppt/slides/slide{n}.xml")
}

#[test]
fn every_page_is_turned_to_as_powerpoint_turns_to_it() {
    // One deck states every effect in every direction, the other times, sounds and hidden pages.
    for (name, slides) in [("transitions", 74), ("shows", 5)] {
        let (ours, theirs) = conversions(name);
        let mut effects = 0;
        for n in 1..=slides {
            let page = slide(n);
            let turn = |zip: &[u8]| {
                let xml = part(zip, &page);
                assert!(!xml.is_empty(), "{name}: {page}");
                short(&resolved(zip, &page, element(&xml, "p:transition")))
            };
            let expected = turn(&theirs);
            effects += usize::from(!expected.is_empty());
            assert_eq!(turn(&ours), expected, "{name}: {page}");
        }
        assert!(effects > 2, "{name}: {effects} transitions");
    }
}

#[test]
fn the_comments_and_their_authors_are_kept() {
    let (ours, theirs) = conversions("shows");
    for (name, tag) in [
        ("ppt/comments/comment1.xml", "p:cmLst"),
        ("ppt/comments/comment2.xml", "p:cmLst"),
        ("ppt/commentAuthors.xml", "p:cmAuthorLst"),
    ] {
        // A line of a comment ends with either mark in a file, and with the shorter once it is read.
        let theirs = part(&theirs, name).replace("\r\n", "\n");
        let ours = part(&ours, name);
        let expected = element(&theirs, tag);
        assert!(expected.contains("김서연") || expected.contains("<p:cm "));
        assert_eq!(element(&ours, tag), expected, "{name}");
    }
}

#[test]
fn the_custom_shows_and_the_settings_of_the_show_are_kept() {
    for name in ["shows", "window"] {
        let (ours, theirs) = conversions(name);
        let shows = |zip: &[u8]| {
            let presentation = "ppt/presentation.xml";
            let xml = part(zip, presentation);
            resolved(zip, presentation, element(&xml, "p:custShowLst"))
        };
        assert!(shows(&theirs).contains("ppt/slides/slide5.xml"));
        assert_eq!(shows(&ours), shows(&theirs), "{name}");
        // PowerPoint adds the colour of its laser pointer, which the file does not state.
        let settings = |zip: &[u8]| {
            let xml = part(zip, "ppt/presProps.xml");
            let settings = element(&xml, "p:showPr").to_string();
            let extension = element(&settings, "p:extLst").to_string();
            settings.replace(&extension, "")
        };
        assert!(settings(&theirs).contains("p:penClr"));
        assert_eq!(settings(&ours), settings(&theirs), "{name}");
    }
}

#[test]
fn an_action_on_a_shape_or_a_text_does_what_it_does_in_powerpoint() {
    let (ours, theirs) = conversions("shows");
    let mut found = 0;
    for n in 1..=2 {
        let page = slide(n);
        // The actions of each shape and of its text, by the shape's name.
        let actions = |zip: &[u8]| -> Vec<(String, Vec<String>)> {
            let xml = part(zip, &page);
            xml.split("<p:sp>")
                .skip(1)
                .map(|shape| {
                    let (_, name) = shape.split_once(" name=\"").expect("a name");
                    let actions = ["a:hlinkClick", "a:hlinkHover", "a:hlinkMouseOver"]
                        .iter()
                        .map(|tag| short(&resolved(zip, &page, element(shape, tag))))
                        .collect();
                    (name.split('"').next().unwrap().to_string(), actions)
                })
                .collect()
        };
        let expected = actions(&theirs);
        found += expected
            .iter()
            .flat_map(|(_, actions)| actions)
            .filter(|a| !a.is_empty())
            .count();
        assert_eq!(actions(&ours), expected, "{page}");
    }
    assert_eq!(found, 21);
}

#[test]
fn an_object_of_another_program_keeps_its_data_its_link_and_its_picture() {
    let (ours, theirs) = conversions("objects");
    for n in 1..=3 {
        let page = slide(n);
        let object = |zip: &[u8]| {
            let xml = part(zip, &page);
            let frame = element(&xml, "p:graphicFrame").to_string();
            // PowerPoint writes the object twice, the second time with its picture.
            let object = &frame[frame.rfind("<p:oleObj ").expect("the object")..];
            let start = object[..object.find('>').unwrap()].to_string();
            let picture = element(object, "a:blip");
            let picture = &picture[..picture.find('>').unwrap()];
            let kind = ["p:embed", "p:link"]
                .iter()
                .map(|tag| element(object, tag))
                .collect::<String>();
            // The size of the object's own drawing is worked out from the picture.
            let start: String = start
                .split(' ')
                .filter(|a| !a.starts_with("imgW=") && !a.starts_with("imgH="))
                .collect::<Vec<_>>()
                .join(" ");
            [
                resolved(zip, &page, &start),
                kind,
                resolved(zip, &page, picture.trim_end_matches('/')),
                element(&frame, "p:xfrm").to_string(),
            ]
        };
        assert_eq!(object(&ours), object(&theirs), "{page}");
    }
    assert_eq!(
        bytes(&ours, "ppt/embeddings/oleObject1.bin"),
        bytes(&theirs, "ppt/embeddings/oleObject1.bin")
    );
}

/// The solid fill of each shape of the slide `xml`, in document order: empty for a shape with
/// another fill or with none.
fn solid_fills(xml: &str) -> Vec<&str> {
    xml.split("<p:sp>")
        .skip(1)
        .map(|shape| {
            let own = element(shape, "p:spPr");
            // What stands in an extension or in the line is not the fill.
            let own = own.split("<a:extLst>").next().unwrap_or(own);
            let own = own.split("<a:ln").next().unwrap_or(own);
            element(own, "a:solidFill")
        })
        .collect()
}

#[test]
fn a_shape_that_states_no_colour_is_white_and_not_the_accent_of_the_drawing() {
    let (ours, theirs) = conversions("targets");
    let mut white = 0;
    for n in 1..=8 {
        let theirs = part(&theirs, &slide(n));
        let expected = solid_fills(&theirs);
        assert_eq!(solid_fills(&part(&ours, &slide(n))), expected, "slide {n}");
        white += expected
            .iter()
            .filter(|fill| fill.contains("val=\"FFFFFF\""))
            .count();
    }
    assert!(white > 0, "the deck holds no such shape");
}
