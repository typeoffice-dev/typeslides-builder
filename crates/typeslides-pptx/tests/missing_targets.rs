//! What a package names and lacks is left out, with what is nothing without it, and told: every
//! reference of the deck read names something the deck holds. PowerPoint 16.114's own answers to the
//! same decks: `testing/powerpoint-probes/missing-targets`.

mod any_tree;
mod stand_ins;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::Event;
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typeslides_pptx::{Content, Disassembled, Package, assemble, disassemble, read, write};

use crate::missing_target_cases::{Case, cases};
use crate::package_files::edited;

/// A case, the part of the deck as it is written again that shows what is left, what that holds no
/// more, what it still holds, and what is told; `{}` stands for what the lost reference names.
type Row = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);

const LEFT: [Row; 21] = [
    (
        "sound",
        "ppt/slides/slide1.xml",
        "<p:timing>",
        "name=\"testMP3lyrics\"",
        &["ppt/slides/slide1.xml: a:audioFile of \"testMP3lyrics\": it names {}"],
    ),
    (
        "video",
        "ppt/slides/slide1.xml",
        "<p:timing>",
        "name=\"test-video\"",
        &["ppt/slides/slide1.xml: a:videoFile of \"test-video\": it names {}"],
    ),
    (
        "click-sound",
        "ppt/slides/slide2.xml",
        "<a:snd ",
        "name=\"Over sound\"",
        &["ppt/slides/slide2.xml: a:snd of \"Over sound\": it names {}"],
    ),
    (
        "transition-sound",
        "ppt/slides/slide1.xml",
        "<p:sndAc>",
        "<p:push dir=\"u\"/>",
        &["ppt/slides/slide1.xml: p:snd: it names {}"],
    ),
    (
        "effect-sound",
        "ppt/slides/slide4.xml",
        "<p:subTnLst>",
        "presetID=\"1\"",
        &["ppt/slides/slide4.xml: p:sndTgt: it names {}"],
    ),
    (
        "chart",
        "ppt/slides/slide1.xml",
        "name=\"Chart ko-KR\"",
        "<c:chart ",
        &["ppt/slides/slide1.xml: p:graphicFrame \"Chart ko-KR\": its c:chart names {}"],
    ),
    (
        "extended-chart",
        "ppt/slides/slide2.xml",
        "<cx:chart ",
        "<p:spTree>",
        &["ppt/slides/slide2.xml: p:graphicFrame \"Chart 2\": its cx:chart names {}"],
    ),
    (
        "workbook",
        "ppt/charts/chart2.xml",
        "<c:externalData ",
        "<c:plotArea>",
        &["ppt/charts/chart2.xml: c:externalData: it names {}"],
    ),
    (
        "ink",
        "ppt/slides/slide1.xml",
        "<p:contentPart ",
        "<p:spTree>",
        &["ppt/slides/slide1.xml: p:contentPart \"Ink bare\": it names {}"],
    ),
    (
        "ink-p14",
        "ppt/slides/slide2.xml",
        "<mc:AlternateContent",
        "<p:pic>",
        &[
            "ppt/slides/slide1.xml: p14:contentPart \"Ink p14\": it names {}",
            "ppt/slides/slide2.xml: p14:contentPart \"Ink p14\": it names {}",
        ],
    ),
    (
        "diagram-data",
        "ppt/slides/slide1.xml",
        "<dgm:relIds ",
        "<p:sp>",
        &["ppt/slides/slide1.xml: p:graphicFrame \"Diagram\": its dgm:relIds names {}"],
    ),
    (
        "diagram-layout",
        DIAGRAM_RELS,
        "diagramLayout",
        "diagramData",
        &[NO_LAYOUT],
    ),
    (
        "diagram-style",
        DIAGRAM_RELS,
        "diagramQuickStyle",
        "diagramData",
        &[NO_STYLE],
    ),
    (
        "diagram-colors",
        DIAGRAM_RELS,
        "diagramColors",
        "diagramData",
        &[NO_COLORS],
    ),
    (
        "diagram-own-layout",
        DIAGRAM_RELS,
        "diagramLayout",
        "diagramData",
        &[NO_LAYOUT],
    ),
    (
        "font-regular",
        "ppt/presentation.xml",
        "<p:regular ",
        "<p:bold ",
        &["ppt/presentation.xml: p:regular of \"Crimson Text\": it names {}"],
    ),
    (
        "font-bold",
        "ppt/presentation.xml",
        "<p:bold ",
        "<p:regular ",
        &["ppt/presentation.xml: p:bold of \"Crimson Text\": it names {}"],
    ),
    (
        "tags-presentation",
        "ppt/presentation.xml",
        "<p:custDataLst>",
        "<p:sldIdLst>",
        &["ppt/presentation.xml: p:tags: it names {}"],
    ),
    (
        "tags-slide",
        "ppt/slides/slide2.xml",
        "<p:custDataLst>",
        "<p:spTree>",
        &["ppt/slides/slide2.xml: p:tags: it names {}"],
    ),
    (
        "tags-layout",
        "ppt/slideLayouts/slideLayout1.xml",
        "<p:tags r:id=\"rId3\"/>",
        "name=\"HeaderTOCPlaceholder\"",
        &["ppt/slideLayouts/slideLayout1.xml: p:tags of \"HeaderTOCPlaceholder\": it names {}"],
    ),
    (
        "tags-master",
        "ppt/slideMasters/slideMaster1.xml",
        "<p:tags r:id=\"rId4\"/>",
        "name=\"Object 4\"",
        &["ppt/slideMasters/slideMaster1.xml: p:tags of \"Object 4\": it names {}"],
    ),
];

/// What is told of a part of the package behind its name, when nothing leads to it.
const UNLED: &str = ": nothing that is read leads to it";

const DIAGRAM_RELS: &str = "ppt/slides/_rels/slide1.xml.rels";
const NO_LAYOUT: &str = "ppt/diagrams/data1.xml: its layout definition, {}; PowerPoint takes the one the data model names";
const NO_STYLE: &str = "ppt/diagrams/data1.xml: its quick style definition, {}; PowerPoint takes the one the data model names";
const NO_COLORS: &str = "ppt/diagrams/data1.xml: its colors definition, {}; PowerPoint takes the one the data model names";

/// The text of the part `name` of `package`.
fn text(package: &Package, name: &str) -> String {
    let part = package.parts.iter().find(|p| p.name == name);
    match &part.unwrap_or_else(|| panic!("no {name}")).content {
        Content::Typed { root, .. } => root.write(),
        Content::Xml(xml) => String::from_utf8(xml.clone()).unwrap(),
        Content::Binary(_) => panic!("{name} is no text"),
    }
}

/// Each `r:` attribute of the tags of `xml` as its element, its name and its value.
fn references(xml: &str) -> Vec<(String, String, String)> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    loop {
        let tag = match reader.read_event().unwrap() {
            Event::Start(tag) | Event::Empty(tag) => tag,
            Event::Eof => return out,
            _ => continue,
        };
        for attribute in tag.attributes() {
            let attribute = attribute.unwrap();
            if let Some(name) = attribute.key.as_ref().strip_prefix("r:") {
                let element = tag.name().as_ref().to_string();
                out.push((element, name.to_string(), attribute.value.to_string()));
            }
        }
    }
}

/// The references of `package` that name no relationship of their part, and the relationships that
/// lead to no part, but for those of a diagram to a definition it lacks and references that name
/// nothing at all.
fn dangling(package: &Package) -> Vec<String> {
    let parts: BTreeSet<&str> = package.parts.iter().map(|p| p.name.as_str()).collect();
    let mut out = Vec::new();
    for part in &package.parts {
        let Content::Typed { root, .. } = &part.content else {
            continue;
        };
        let (folder, file) = part.name.rsplit_once('/').unwrap();
        let rels = format!("{folder}/_rels/{file}.rels");
        let mut targets: BTreeMap<String, String> = BTreeMap::new();
        if parts.contains(rels.as_str()) {
            for entry in text(package, &rels).split("<Relationship ").skip(1) {
                let value = |key: &str| {
                    let value = entry.split(&format!("{key}=\"")).nth(1);
                    value.and_then(|v| v.split('"').next()).unwrap_or_default()
                };
                let mut path: Vec<&str> = folder.split('/').collect();
                for step in value("Target").split('/') {
                    match step {
                        ".." => {
                            path.pop();
                        }
                        step => path.push(step),
                    }
                }
                let target = match value("TargetMode") {
                    "External" => String::new(),
                    _ => path.join("/"),
                };
                targets.insert(value("Id").to_string(), target);
            }
        }
        for (element, name, id) in references(&root.write()) {
            let is_definition = element == "dgm:relIds" && name != "dm";
            if !id.is_empty() && !is_definition && !targets.contains_key(&id) {
                out.push(format!("{}: {element} r:{name}={id:?}", part.name));
            }
        }
        for (id, target) in targets {
            if !target.is_empty() && !target.contains('#') && !parts.contains(target.as_str()) {
                out.push(format!("{rels}: {id} leads to {target}"));
            }
        }
    }
    out
}

/// The bytes of the deck `deck` under `testing`.
fn deck(deck: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing");
    fs::read(path.join(deck)).unwrap()
}

/// The text of a part, and what is written in its place.
type Change<'t> = (&'t str, &'t str, &'t str);

/// The deck `name` under `testing` read with each of `changes` made.
fn changed(name: &str, changes: &[Change<'_>]) -> Disassembled {
    let bytes = edited(&deck(name), |files| {
        for (part, from, to) in changes {
            let text = String::from_utf8(files[*part].clone()).unwrap();
            assert!(text.contains(from), "{part}: {from}");
            files.insert(part.to_string(), text.replace(from, to).into_bytes());
        }
    });
    disassemble(&read(&bytes).unwrap()).unwrap()
}

/// The package `back` is written as again.
fn written(back: &Disassembled) -> Package {
    read(&write(&assemble(&back.deck).unwrap()).unwrap()).unwrap()
}

/// `line` with what its lost reference names put in the place of `{}`.
fn told(line: &str, case: &Case, by_relationship: bool) -> String {
    let is_definition = line.contains(" definition, ");
    let names = match (by_relationship, is_definition) {
        (false, _) => format!("{}, which the package lacks", case.part),
        (true, true) => "to which no relationship leads".to_string(),
        (true, false) => "the relationship, which the part lacks".to_string(),
    };
    line.replace("{}", &names)
}

/// `line` without the identifier of the relationship it tells of.
fn unnumbered(line: &str) -> String {
    match line.split_once("the relationship \"") {
        Some((before, id)) => {
            let after = id.split_once('"').unwrap().1;
            format!("{before}the relationship{after}")
        }
        None => line.to_string(),
    }
}

#[test]
fn what_an_element_names_and_the_package_lacks_goes_with_what_is_nothing_without_it() {
    let cases: BTreeMap<&str, Case> = cases().into_iter().map(|c| (c.name, c)).collect();
    assert_eq!(cases.len(), LEFT.len());
    let mut wrong = Vec::new();
    for (name, part, gone, stays, lines) in LEFT {
        let case = &cases[name];
        let manifest = env!("CARGO_MANIFEST_DIR");
        let whole = disassemble(&read(&case.whole(manifest)).unwrap()).unwrap();
        let of_the_part = |line: &&String| line.contains(case.part);
        if let Some(line) = whole.dropped.iter().find(of_the_part) {
            wrong.push(format!("{name}: the whole deck tells {line}"));
        }
        for by_relationship in [false, true] {
            let bytes = match by_relationship {
                false => case.without_part(manifest),
                true => case.without_relationship(manifest),
            };
            let back = disassemble(&read(&bytes).unwrap()).unwrap();
            let expected: Vec<String> = lines
                .iter()
                .map(|line| told(line, case, by_relationship))
                .collect();
            let lines: Vec<String> = back.dropped.iter().map(|l| unnumbered(l)).collect();
            let along = |line: &String| {
                line.ends_with(UNLED) || line.ends_with(", which only what is left out names")
            };
            let (along, lines): (Vec<_>, Vec<_>) = lines.into_iter().partition(along);
            // The part is told where it is there and no relationship leads to it.
            if along.contains(&format!("{}{UNLED}", case.part)) != by_relationship {
                wrong.push(format!("{name}: told {along:#?}"));
            }
            if lines != expected {
                wrong.push(format!("{name}: told {lines:#?}, not {expected:#?}"));
            }
            for line in along.iter().filter(|line| !line.ends_with(UNLED)) {
                let of = expected[0].split(": ").next().unwrap();
                if !line.starts_with(&format!("{of}: a relationship to ppt/")) {
                    wrong.push(format!("{name}: {line}"));
                }
            }
            let package = written(&back);
            let xml = text(&package, part);
            if xml.contains(gone) || !xml.contains(stays) {
                wrong.push(format!("{name}: {gone} or no {stays} in {part}: {xml}"));
            }
            let dangling = dangling(&package);
            if !dangling.is_empty() {
                wrong.push(format!("{name}: {}", dangling.join("; ")));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A Zenodo deck relates a slide's SVG picture to `ppt/slides/NULL`, which the package does not
/// hold, and names that relationship in an `asvg:svgBlip`, which stands without it.
#[test]
fn an_attribute_naming_a_relationship_to_a_missing_part_is_left_out() {
    let bytes = deck("corpus/decks/zenodo/5535654-OEGlobal-Public.pptx");
    let back = disassemble(&read(&bytes).unwrap()).unwrap();
    assert_eq!(
        back.dropped,
        vec!["ppt/slides/slide19.xml: a relationship to ppt/slides/NULL, which the package lacks"]
    );
    let package = written(&back);
    assert!(text(&package, "ppt/slides/slide19.xml").contains("<asvg:svgBlip"));
    assert_eq!(dangling(&package), [""; 0]);
}

const PRESENTATION: &str = "ppt/presentation.xml";
const VIEW: &str = "ppt/viewProps.xml";

/// Five slides, two custom shows that list them, comments and notes.
const SHOWS: &str = "package-files/binary/powerpoint/window.pptx";

/// The outline view of a deck that lists its slides one to three.
const OUTLINE: &str = concat!(
    "<p:outlineViewPr><p:cViewPr><p:scale><a:sx n=\"33\" d=\"100\"/><a:sy n=\"33\" d=\"100\"/>",
    "</p:scale><p:origin x=\"0\" y=\"0\"/></p:cViewPr><p:sldLst><p:sld r:id=\"rId1\"/>",
    "<p:sld r:id=\"rId2\" collapse=\"1\"/><p:sld r:id=\"rId3\" collapse=\"1\"/></p:sldLst>",
    "</p:outlineViewPr><p:notesTextViewPr>",
);

/// [`SHOWS`] with [`OUTLINE`], the third slide left out of the list of its slides or in it.
fn listed(third: bool) -> Disassembled {
    let bytes = edited(&deck(SHOWS), |files| {
        let mut change = |part: &str, from: &str, to: &str| {
            let text = String::from_utf8(files[part].clone()).unwrap();
            assert!(text.contains(from), "{part}: {from}");
            files.insert(part.to_string(), text.replacen(from, to, 1).into_bytes());
        };
        change(VIEW, "<p:notesTextViewPr>", OUTLINE);
        if !third {
            change(PRESENTATION, "<p:sldId id=\"258\" r:id=\"rId4\"/>", "");
        }
        let slides: String = (1..=3)
            .map(|n| {
                format!(
                    "<Relationship Id=\"rId{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{n}.xml\"/>"
                )
            })
            .collect();
        let rels = format!(
            "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{slides}</Relationships>"
        );
        files.insert("ppt/_rels/viewProps.xml.rels".into(), rels.into_bytes());
    });
    disassemble(&read(&bytes).unwrap()).unwrap()
}

/// The keys of the slides that `ids` name among the relationships `rels`.
fn keys<'i>(
    ids: impl IntoIterator<Item = &'i Option<String>>,
    rels: &[Relationship],
) -> Vec<String> {
    let key = |id: &Option<String>| {
        let rel = rels.iter().find(|r| Some(&r.id) == id.as_ref());
        match &rel.expect("a relationship").target {
            RelTarget::Product(ProductTarget::Unit(key)) => key.clone(),
            other => panic!("{other:?}"),
        }
    };
    ids.into_iter().map(key).collect()
}

/// The slides a deck lists beside its own list of them, by their keys.
#[derive(Debug, PartialEq)]
struct Lists {
    /// Those of each custom show.
    shows: Vec<Vec<String>>,
    /// Those of the outline view, each with whether it is collapsed.
    outline: Vec<(String, Option<bool>)>,
}

/// The slides the custom shows and the outline view of `back` list.
fn lists(back: &Disassembled) -> Lists {
    let deck = &back.deck;
    let shows = deck.presentation.cust_show_lst.iter();
    let shows = shows.flat_map(|l| &l.cust_show).map(|show| {
        let slides = show.sld_lst.iter().flat_map(|l| &l.sld);
        keys(slides.map(|s| &s.r_id), &deck.presentation_rels)
    });
    let view = deck.view_properties.as_ref().unwrap();
    let outline = view.outline_view_pr.as_ref().unwrap();
    let entries = outline.sld_lst.iter().flat_map(|l| &l.sld);
    let slides = keys(entries.clone().map(|s| &s.r_id), &deck.view_properties_rels);
    let slides = slides.into_iter().zip(entries.map(|s| s.collapse));
    Lists {
        shows: shows.collect(),
        outline: slides.collect(),
    }
}

#[test]
fn a_custom_show_and_the_outline_view_list_the_slides_of_the_presentation() {
    let whole = listed(true);
    let key = |i: usize| whole.deck.slides[i].key.clone();
    let (first, second, third, last) = (key(0), key(1), key(2), key(4));
    assert_eq!(
        lists(&whole),
        Lists {
            shows: vec![
                vec![first.clone(), third.clone()],
                vec![last.clone(), third.clone(), first.clone(), third.clone()],
            ],
            outline: vec![
                (first.clone(), None),
                (second.clone(), Some(true)),
                (third, Some(true)),
            ],
        }
    );
    assert_eq!(dangling(&written(&whole)), [""; 0]);

    let fewer = listed(false);
    assert_eq!(
        lists(&fewer),
        Lists {
            shows: vec![vec![first.clone()], vec![last, first.clone()]],
            outline: vec![(first, None), (second, Some(true))],
        }
    );
    let names = "it names ppt/slides/slide3.xml, which is no slide of the presentation";
    let told: Vec<&String> = fewer
        .dropped
        .iter()
        .filter(|line| line.contains("p:sld"))
        .collect();
    assert_eq!(
        told,
        [
            &format!("{PRESENTATION}: p:sld of \"Short\": {names}"),
            &format!("{PRESENTATION}: p:sld of \"거꼭로\": {names}"),
            &format!("{PRESENTATION}: p:sld of \"거꼭로\": {names}"),
            &format!("{VIEW}: p:sld: {names}"),
        ]
    );
    // The link of a slide to one the presentation does not list is told as one that leads nowhere.
    let mut left = dangling(&written(&fewer));
    left.retain(|line| !line.contains(": a:hlink"));
    assert_eq!(left, [""; 0]);
}

/// One slide with two charts, a title and a text beside them.
const CHARTS: &str = "corpus/decks/generated/locale-formats.pptx";
const CHART: &str = "ppt/charts/chart1.xml";
const SLIDE: &str = "ppt/slides/slide1.xml";
const SLIDE_RELS: &str = "ppt/slides/_rels/slide1.xml.rels";

/// What stands on the slide of [`CHARTS`], by the names of its shapes.
fn on_the_slide(back: &Disassembled) -> Vec<String> {
    let xml = text(&written(back), SLIDE);
    let names = xml.split("<p:cNvPr ").skip(1).map(|shape| {
        let name = shape.split("name=\"").nth(1).unwrap();
        name.split('"').next().unwrap().to_string()
    });
    names.filter(|name| !name.is_empty()).collect()
}

#[test]
fn a_chart_the_deck_cannot_hold_goes_with_its_frame_and_the_slide_stays() {
    let whole = changed(CHARTS, &[]);
    let mut left = on_the_slide(&whole);
    left.retain(|name| name != "Chart ko-KR");
    let cases: [(&[Change<'_>], &str); 3] = [
        (
            &[
                (CHART, "<c:chartSpace", "<c:userShapes"),
                (CHART, "</c:chartSpace>", "</c:userShapes>"),
            ],
            "ppt/charts/chart1.xml, which cannot be read",
        ),
        (
            &[(
                SLIDE_RELS,
                "Target=\"../charts/chart1.xml\"",
                "Target=\"https://example.com/chart1.xml\" TargetMode=\"External\"",
            )],
            "https://example.com/chart1.xml, which is outside the package",
        ),
        (
            &[(
                SLIDE_RELS,
                "relationships/chart\" Target=\"../charts/chart1.xml\"",
                "relationships/image\" Target=\"../charts/chart1.xml\"",
            )],
            "ppt/charts/chart1.xml by a relationship of type http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
        ),
    ];
    for (changes, names) in cases {
        let back = changed(CHARTS, changes);
        let line = format!("{SLIDE}: p:graphicFrame \"Chart ko-KR\": its c:chart names {names}");
        assert!(back.dropped.contains(&line), "{names}: {:?}", back.dropped);
        assert_eq!(on_the_slide(&back), left, "{names}");
        assert_eq!(dangling(&written(&back)), [""; 0], "{names}");
    }
}

#[test]
fn a_group_goes_with_the_last_of_its_shapes() {
    let group = concat!(
        "<p:grpSp><p:nvGrpSpPr><p:cNvPr id=\"90\" name=\"Around\"/><p:cNvGrpSpPr/><p:nvPr/>",
        "</p:nvGrpSpPr><p:grpSpPr/><p:graphicFrame>",
    );
    let frame = "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"3\" name=\"Chart ko-KR\"/>";
    let grouped = frame.replacen("<p:graphicFrame>", group, 1);
    // The frame of the first chart ends where the second's begins.
    let next = "</p:graphicFrame><p:graphicFrame>";
    let alone = "</p:graphicFrame></p:grpSp><p:graphicFrame>";
    let beside = "</p:graphicFrame><p:sp><p:nvSpPr><p:cNvPr id=\"91\" name=\"Beside\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp></p:grpSp><p:graphicFrame>";
    let lost = (
        "Target=\"../charts/chart1.xml\"",
        "Target=\"../charts/none.xml\"",
    );
    for (end, stays) in [(alone, vec![]), (beside, vec!["Around", "Beside"])] {
        let back = changed(
            CHARTS,
            &[
                (SLIDE, frame, &grouped),
                (SLIDE, next, end),
                (SLIDE_RELS, lost.0, lost.1),
            ],
        );
        let named = on_the_slide(&back);
        let of_group: Vec<&str> = named
            .iter()
            .map(String::as_str)
            .filter(|name| ["Around", "Chart ko-KR", "Beside"].contains(name))
            .collect();
        assert_eq!(of_group, stays);
        assert!(named.iter().any(|name| name == "Chart de-DE"));
        let told: Vec<&String> = back
            .dropped
            .iter()
            .filter(|l| l.contains("names"))
            .collect();
        assert_eq!(
            told,
            [&format!(
                "{SLIDE}: p:graphicFrame \"Chart ko-KR\": its c:chart names ppt/charts/none.xml, which the package lacks"
            )]
        );
    }
}

#[test]
fn comments_and_settings_the_package_lacks_are_told_and_the_deck_stays() {
    let modern = "corpus/decks/powerpoint/comments-modern.pptx";
    let cases = [
        (modern, SLIDE, "ppt/comments/modernComment_100_8AE19DDF.xml"),
        (SHOWS, SLIDE, "ppt/comments/comment1.xml"),
        (SHOWS, PRESENTATION, "ppt/presProps.xml"),
        (SHOWS, PRESENTATION, VIEW),
        (SHOWS, PRESENTATION, "ppt/tableStyles.xml"),
    ];
    for (name, from, part) in cases {
        let bytes = edited(&deck(name), |files| {
            files.remove(part).expect("the part");
        });
        let back = disassemble(&read(&bytes).unwrap()).unwrap();
        let line = format!("{from}: a relationship to {part}, which the package lacks");
        assert!(back.dropped.contains(&line), "{part}: {:?}", back.dropped);
        let whole = changed(name, &[]);
        assert_eq!(back.deck.slides.len(), whole.deck.slides.len(), "{part}");
        assert_eq!(dangling(&written(&back)), [""; 0], "{part}");
    }
    let back = changed(
        modern,
        &[(SLIDE_RELS, "2018/10/relationships/comments", "none")],
    );
    let line = format!("{SLIDE}: its comments, to which no relationship leads");
    assert!(back.dropped.contains(&line), "{:?}", back.dropped);
    assert!(back.deck.slides[0].comments.is_empty());
}
