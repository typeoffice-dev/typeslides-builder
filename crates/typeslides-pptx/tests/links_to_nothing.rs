//! The links of each kind of part that name a slide or a custom show the package does not hold, and
//! the slides the links of a notes page go to. PowerPoint 16.114 asks to repair a deck for either
//! on a slide, a slide layout or a master and in a SmartArt, and opens one that has it in a comment,
//! in the text of a chart or on a shape over a chart. On a notes page it asks for the custom show
//! alone (`testing/powerpoint-probes/numbered-jumps`).

use std::fs;
use std::path::Path;

use typecore_model::relationship::{ProductTarget, RelKind, RelTarget, Relationship};
use typeslides_model::deck::SLIDE_RELATIONSHIP;
use typeslides_pptx::{Disassembled, assemble, disassemble, read, write};

use crate::package_files::{edited, files_of};

const NAMESPACES: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";
const JUMP: &str = "ppaction://hlinksldjump";
const NO_ACTION: &str = "ppaction://noaction";
/// The action of a link to a custom show no deck here has.
const LOST_SHOW: &str = "ppaction://customshow?id=7&amp;return=true";

/// A place a link can be put at: the start tag it goes into, of a part of a deck of the corpus.
struct Place {
    deck: &'static str,
    part: &'static str,
    tag: &'static str,
    /// How a warning calls the part.
    called: &'static str,
}

const fn at(
    deck: &'static str,
    part: &'static str,
    tag: &'static str,
    called: &'static str,
) -> Place {
    Place {
        deck,
        part,
        tag,
        called,
    }
}

const NOTED: &str = "shapecrawler/autoshape-case012.pptx";
const ORGANISED: &str = "tika/testPPT_diagramData.pptx";

/// The places a link that leads nowhere has to be mended at for PowerPoint to open the deck.
const MENDED: [Place; 7] = [
    at(
        NOTED,
        "ppt/slides/slide1.xml",
        r#"<p:cNvPr id="2" name="Shape 1"/>"#,
        "slide1",
    ),
    at(
        NOTED,
        "ppt/slideLayouts/slideLayout1.xml",
        r#"<p:cNvPr id="2" name="Holder 2"/>"#,
        "the slide layout slideLayout1",
    ),
    at(
        NOTED,
        "ppt/slideMasters/slideMaster1.xml",
        r#"<p:cNvPr id="4" name="Holder 4"/>"#,
        "the slide master slideMaster1",
    ),
    at(
        NOTED,
        "ppt/notesMasters/notesMaster1.xml",
        r#"<p:cNvPr id="1" name=""/>"#,
        "the notes master",
    ),
    at(
        NOTED,
        "ppt/handoutMasters/handoutMaster1.xml",
        r#"<p:cNvPr id="2" name="Header Placeholder 1"/>"#,
        "the handout master",
    ),
    at(
        ORGANISED,
        "ppt/diagrams/data1.xml",
        r#"<a:rPr lang="en-US" dirty="0"/>"#,
        "ppt/diagrams/data1.xml",
    ),
    // The drawing repeats what the data says, so nothing is told of it.
    at(
        ORGANISED,
        "ppt/diagrams/drawing1.xml",
        r#"<a:rPr lang="en-US" sz="3100" kern="1200" dirty="0"/>"#,
        "",
    ),
];

/// The place that asks for a link to a custom show and keeps a slide jump.
const NOTES: Place = at(
    NOTED,
    "ppt/notesSlides/notesSlide1.xml",
    r#"<p:cNvPr id="2" name="Notes Placeholder"/>"#,
    "the notes of slide1",
);

/// The places PowerPoint opens a deck with either link at, and keeps it.
const KEPT: [Place; 3] = [
    at(
        "powerpoint/comments-modern.pptx",
        "ppt/comments/modernComment_100_8AE19DDF.xml",
        "<a:r>",
        "",
    ),
    at(
        "shapecrawler/005-chart.pptx",
        "ppt/charts/chart1.xml",
        r#"<a:rPr lang="ru-RU" dirty="0">"#,
        "",
    ),
    at(
        "shapecrawler/021.pptx",
        "ppt/drawings/drawing1.xml",
        r#"<cdr:cNvPr id="2" name="TextBox 1"/>"#,
        "",
    ),
];

impl Place {
    fn package(&self) -> Vec<u8> {
        let decks = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/corpus/decks");
        fs::read(decks.join(self.deck)).unwrap()
    }

    /// The deck of this place with `link` put there, read.
    fn with(&self, link: &str) -> Disassembled {
        let bytes = edited(&self.package(), |files| {
            let xml = String::from_utf8(files[self.part].clone()).unwrap();
            files.insert(self.part.into(), self.linked(&xml, link).into_bytes());
        });
        disassemble(&read(&bytes).unwrap()).unwrap()
    }

    /// `xml` with `link` in the element of this place: the only child of an empty one, the last
    /// of one that has children, and the properties of a run that states none.
    fn linked(&self, xml: &str, link: &str) -> String {
        let (before, after) = xml.split_once(self.tag).expect(self.part);
        if self.tag == "<a:r>" {
            return format!("{before}<a:r><a:rPr>{link}</a:rPr>{after}");
        }
        let name = self.tag[1..].split([' ', '>']).next().unwrap();
        if let Some(open) = self.tag.strip_suffix("/>") {
            return format!("{before}{open}>{link}</{name}>{after}");
        }
        let (inside, after) = after.split_once(&format!("</{name}>")).expect(self.part);
        format!("{before}{}{inside}{link}</{name}>{after}", self.tag)
    }
}

/// A link of `element` to `action`, whose relationship the part does not hold: `id` names it, or the
/// link names none.
fn link(element: &str, id: Option<&str>, action: &str) -> String {
    let id = id.map_or_else(String::new, |id| format!(" r:id=\"{id}\""));
    format!("<{element} {NAMESPACES}{id} action=\"{action}\"/>")
}

/// The package `back` is written as.
fn rewritten(back: &Disassembled) -> Vec<u8> {
    write(&assemble(&back.deck).unwrap_or_else(|e| panic!("{e}"))).unwrap()
}

/// How often the parts of `package` hold `text`.
fn count(package: &[u8], text: &str) -> usize {
    let xml = |data: &Vec<u8>| String::from_utf8_lossy(data).matches(text).count();
    files_of(package).values().map(xml).sum()
}

#[test]
fn a_jump_without_its_slide_does_nothing_where_powerpoint_asks_to_repair_it() {
    for place in &MENDED {
        let plain = rewritten(&place.with(""));
        for id in [None, Some(""), Some("rId77")] {
            let back = place.with(&link("a:hlinkClick", id, JUMP));
            let package = rewritten(&back);
            assert_eq!(count(&package, JUMP), count(&plain, JUMP), "{}", place.part);
            assert_eq!(
                count(&package, NO_ACTION),
                count(&plain, NO_ACTION) + 1,
                "{} {id:?}",
                place.part
            );
            let told = id == Some("rId77") && !place.called.is_empty();
            let expected = format!(
                "{}: links that lead nowhere, their relationship is not in the file: 1, the first \
                 names \"rId77\"",
                place.called
            );
            assert_eq!(
                back.warnings.contains(&expected),
                told,
                "{:?}",
                back.warnings
            );
        }
    }
}

#[test]
fn a_jump_without_its_slide_stays_where_powerpoint_keeps_it() {
    for place in KEPT.iter().chain([&NOTES]) {
        let plain = rewritten(&place.with(""));
        let back = place.with(&link("a:hlinkClick", Some(""), JUMP));
        let package = rewritten(&back);
        assert_eq!(
            count(&package, JUMP),
            count(&plain, JUMP) + 1,
            "{}",
            place.part
        );
        assert_eq!(
            count(&package, NO_ACTION),
            count(&plain, NO_ACTION),
            "{}",
            place.part
        );
    }
}

/// The link of a shape for the pointer is a link as its click's is.
#[test]
fn a_jump_for_the_pointer_without_its_slide_does_nothing() {
    let back = MENDED[0].with(&link("a:hlinkHover", Some(""), JUMP));
    let package = rewritten(&back);
    assert_eq!(count(&package, JUMP), 0);
    assert_eq!(count(&package, NO_ACTION), 1);
}

#[test]
fn a_link_to_a_custom_show_that_is_not_there_does_nothing_and_is_told() {
    for place in MENDED.iter().chain([&NOTES]) {
        let plain = rewritten(&place.with(""));
        for id in [None, Some("")] {
            let back = place.with(&link("a:hlinkClick", id, LOST_SHOW));
            let package = rewritten(&back);
            assert_eq!(count(&package, "customshow"), 0, "{} {id:?}", place.part);
            assert_eq!(
                count(&package, NO_ACTION),
                count(&plain, NO_ACTION) + 1,
                "{} {id:?}",
                place.part
            );
            let expected = format!(
                "{}: links to a custom show the presentation does not have, which do nothing: 1, \
                 the first names the show 7",
                place.called
            );
            assert_eq!(
                back.warnings.contains(&expected),
                !place.called.is_empty(),
                "{:?}",
                back.warnings
            );
        }
    }
}

#[test]
fn a_link_to_a_custom_show_that_is_not_there_stays_where_powerpoint_keeps_it() {
    for place in &KEPT {
        let package = rewritten(&place.with(&link("a:hlinkClick", Some(""), LOST_SHOW)));
        assert_eq!(count(&package, LOST_SHOW), 1, "{}", place.part);
    }
}

/// A notes page relates the slide it is of, and each slide its links go to: PowerPoint 16.114 keeps
/// a link to another slide, one to the page's own slide and one to an address.
#[test]
fn the_links_of_a_notes_page_keep_the_slides_they_go_to() {
    const PAGE: &str = "ppt/notesSlides/notesSlide1.xml";
    const RELS: &str = "ppt/notesSlides/_rels/notesSlide1.xml.rels";
    let deck = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/shapecrawler/019.pptx");
    let bytes = edited(&fs::read(deck).unwrap(), |files| {
        let xml = String::from_utf8(files[PAGE].clone()).unwrap();
        let run = |id: &str, action: &str| {
            format!(
                "<a:r><a:rPr><a:hlinkClick {NAMESPACES} r:id=\"{id}\"{action}/></a:rPr><a:t>{id}</a:t></a:r>"
            )
        };
        let jump = format!(" action=\"{JUMP}\"");
        let runs = run("rId8", &jump) + &run("rId2", &jump) + &run("rId9", "");
        let end = "<a:endParaRPr";
        let (before, after) = xml.split_once(end).expect("the end of the page's text");
        files.insert(
            PAGE.into(),
            format!("{before}{runs}{end}{after}").into_bytes(),
        );
        let kinds = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let more = format!(
            "<Relationship Id=\"rId8\" Type=\"{kinds}/slide\" Target=\"../slides/slide2.xml\"/><Relationship Id=\"rId9\" Type=\"{kinds}/hyperlink\" Target=\"https://example.com/\" TargetMode=\"External\"/></Relationships>"
        );
        let rels = String::from_utf8(files[RELS].clone()).unwrap();
        assert!(
            rels.contains("Id=\"rId2\"") && rels.contains("slides/slide1.xml"),
            "{rels}"
        );
        files.insert(
            RELS.into(),
            rels.replace("</Relationships>", &more).into_bytes(),
        );
    });

    let back = disassemble(&read(&bytes).unwrap()).unwrap();
    assert_eq!(back.warnings, [""; 0]);
    let slide = |id: &str, key: &str| Relationship {
        id: id.into(),
        kind: SLIDE_RELATIONSHIP,
        target: RelTarget::Product(ProductTarget::Unit(key.into())),
    };
    let address = Relationship {
        id: "rId9".into(),
        kind: RelKind::Hyperlink,
        target: RelTarget::External("https://example.com/".into()),
    };
    let of = |deck: &Disassembled| {
        let page = deck.deck.slides[0].notes.as_ref().expect("a notes page");
        let mut rels = page.rels.clone();
        rels.sort_by(|a, b| a.id.cmp(&b.id));
        rels
    };
    let expected = [slide("rId2", "slide1"), slide("rId8", "slide2"), address];
    assert_eq!(of(&back), expected);

    let again = disassemble(&read(&rewritten(&back)).unwrap()).unwrap();
    assert_eq!(again.warnings, [""; 0]);
    assert_eq!(of(&again), expected);
    assert_eq!(
        again.deck.slides[1]
            .notes
            .as_ref()
            .expect("a notes page")
            .rels,
        [],
        "a page without links relates none"
    );
}
