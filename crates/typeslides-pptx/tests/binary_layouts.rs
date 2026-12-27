//! The theme, the colour map, the slide layouts and the placeholders of a binary presentation that
//! PowerPoint 2007 or later saved, compared with the package PowerPoint 16.114 makes of the same
//! file: a version that knows them keeps them beside the older records.

use crate::binary::{conversions, part};

/// The value of the attribute `name` of the start tag `tag` begins with, empty without one.
fn attribute<'a>(tag: &'a str, name: &str) -> &'a str {
    let start = tag.split('>').next().unwrap_or_default();
    start
        .split_once(&format!(" {name}=\""))
        .and_then(|(_, rest)| rest.split('"').next())
        .unwrap_or_default()
}

/// The elements `tag` of `xml`, each from behind its name to its end.
fn elements<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (start, end) = (format!("<{tag}"), format!("</{tag}>"));
    xml.match_indices(&start)
        .map(|(at, _)| &xml[at + start.len()..])
        .filter(|rest| rest.starts_with([' ', '>', '/']))
        .map(|rest| rest.split(&end).next().unwrap_or(rest))
        .collect()
}

/// What the relationships of the part `name` whose type ends with `kind` lead to, in their order in
/// the lists of the part, each with its identifier.
fn targets(zip: &[u8], name: &str, kind: &str) -> Vec<(String, String)> {
    let (folder, file) = name.rsplit_once('/').expect("a folder");
    let rels = part(zip, &format!("{folder}/_rels/{file}.rels"));
    elements(&rels, "Relationship")
        .into_iter()
        .filter(|r| attribute(r, "Type").ends_with(kind))
        .map(|r| {
            let to = attribute(r, "Target");
            let to = match to.strip_prefix("../") {
                Some(to) => format!("ppt/{to}"),
                None => format!("{folder}/{to}"),
            };
            (attribute(r, "Id").to_string(), to)
        })
        .collect()
}

/// The placeholders of the page `xml` as a line each: what each is, and where where it says so.
fn placeholders(xml: &str) -> Vec<String> {
    elements(xml, "p:sp")
        .into_iter()
        .filter_map(|shape| {
            let ph = elements(shape, "p:ph").into_iter().next()?;
            let frame = elements(shape, "a:xfrm").into_iter().next().unwrap_or("");
            let place = elements(frame, "a:off")
                .into_iter()
                .zip(elements(frame, "a:ext"))
                .next()
                .map(|(at, size)| {
                    let number = |tag, name| attribute(tag, name).to_string();
                    [
                        number(at, "x"),
                        number(at, "y"),
                        number(size, "cx"),
                        number(size, "cy"),
                    ]
                    .join(" ")
                });
            let kind = attribute(ph, "type");
            // PowerPoint numbers the date, the footer and the slide number of a layout anew.
            let index = match kind {
                "dt" | "ftr" | "sldNum" => "",
                _ => attribute(ph, "idx"),
            };
            Some(format!(
                "  {kind} {index} {} at {}",
                attribute(ph, "orient"),
                place.unwrap_or_default()
            ))
        })
        .collect()
}

/// The masters of the package `zip` with their themes and layouts, and the layout of each slide.
fn pages(zip: &[u8]) -> Vec<String> {
    let presentation = part(zip, "ppt/presentation.xml");
    let of = |kind| targets(zip, "ppt/presentation.xml", kind);
    let listed = |xml: &str, tag: &str, among: &[(String, String)]| -> Vec<String> {
        elements(xml, tag)
            .into_iter()
            .map(|entry| {
                let id = attribute(entry, "r:id");
                let found = among.iter().find(|(of, _)| of == id);
                found.expect("the part of the entry").1.clone()
            })
            .collect()
    };
    let named = |xml: &str| attribute(elements(xml, "p:cSld")[0], "name").to_string();
    let mut out = Vec::new();
    for master in listed(&presentation, "p:sldMasterId", &of("/slideMaster")) {
        let xml = part(zip, &master);
        let theme = part(zip, &targets(zip, &master, "/theme")[0].1);
        let colors: Vec<String> = ["dk1", "lt1", "dk2", "lt2", "accent1", "accent6", "hlink"]
            .into_iter()
            .map(|slot| {
                let slot = elements(&theme, &format!("a:{slot}"))[0];
                let system = elements(slot, "a:sysClr")
                    .into_iter()
                    .next()
                    .map(|c| attribute(c, "lastClr"));
                let own = elements(slot, "a:srgbClr")
                    .into_iter()
                    .next()
                    .map(|c| attribute(c, "val"));
                system.or(own).unwrap_or_default().to_string()
            })
            .collect();
        let fonts: Vec<&str> = ["a:majorFont", "a:minorFont"]
            .into_iter()
            .map(|slot| {
                attribute(
                    elements(elements(&theme, slot)[0], "a:latin")[0],
                    "typeface",
                )
            })
            .collect();
        let map = elements(&xml, "p:clrMap")[0];
        out.push(format!(
            "theme {} {} {} map {} {}",
            attribute(elements(&theme, "a:theme")[0], "name"),
            colors.join(" "),
            fonts.join(" "),
            attribute(map, "bg1"),
            attribute(map, "bg2")
        ));
        out.extend(placeholders(&xml));
        for layout in listed(
            &xml,
            "p:sldLayoutId",
            &targets(zip, &master, "/slideLayout"),
        ) {
            let xml = part(zip, &layout);
            let kind = attribute(elements(&xml, "p:sldLayout")[0], "type");
            out.push(format!(" layout {} {kind}", named(&xml)));
            out.extend(placeholders(&xml));
        }
    }
    for slide in listed(&presentation, "p:sldId", &of("/slide")) {
        let layout = &targets(zip, &slide, "/slideLayout")[0].1;
        out.push(format!("slide on {}", named(&part(zip, layout))));
        out.extend(placeholders(&part(zip, &slide)));
    }
    out
}

#[test]
fn the_newer_theme_and_layouts_of_a_deck_are_the_ones_powerpoint_reads() {
    for name in [
        "tables",
        "transitions",
        "builds",
        "emphases",
        "targets",
        "objects",
        "shows",
        "window",
    ] {
        let (ours, powerpoint) = conversions(name);
        assert_eq!(pages(&ours), pages(&powerpoint), "{name}");
    }
}

/// The names, the colours and the further colour schemes of the theme of the first slide master,
/// with the colour map of the master.
fn design(zip: &[u8]) -> [String; 4] {
    let theme = part(zip, "ppt/theme/theme1.xml");
    let master = part(zip, "ppt/slideMasters/slideMaster1.xml");
    let first = |xml: &str, tag: &str| {
        let found = elements(xml, tag).into_iter().next();
        found.unwrap_or_default().to_string()
    };
    let map = first(&master, "p:clrMap");
    [
        attribute(&first(&theme, "a:theme"), "name").to_string(),
        first(&theme, "a:clrScheme"),
        first(&theme, "a:extraClrSchemeLst"),
        map.split('>').next().unwrap_or_default().to_string(),
    ]
}

#[test]
fn a_design_offers_the_colour_schemes_powerpoint_reads_under_the_names_it_gives_them() {
    for name in ["bullets", "backgrounds", "slide_master", "with_textbox"] {
        let (ours, theirs) = conversions(name);
        let expected = design(&theirs);
        assert!(expected[2].contains("bg1=\"dk2\""), "{name}: {expected:?}");
        assert_eq!(design(&ours), expected, "{name}");
    }
}
