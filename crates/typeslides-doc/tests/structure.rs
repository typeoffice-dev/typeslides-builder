//! The components that read the deck structure (`docs/design/deck-inputs.md`, 「덱 구조를
//! 읽는 컴포넌트」): what `Agenda`, `Footnote`, `Footnotes`, `SourceList` and `SlideRef`
//! write, their diagnostics, and the memoized build on the edits that change the structure
//! and on those that do not, equal to the full build and rebuilding only the slides whose
//! expansion read a value that changed.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::DocError;
use typecore_doc::Files;
use typecore_doc::Work;
use typecore_font::AppFonts;
use typecore_registry::node::{Child, Node};
use typeslides_doc::{
    Code, Diagnostic, ENTRY, Memo, SlidesMemo, build, evaluate, export_pptx, read_folder,
};
use typeslides_registry::structure::{
    DeckStructure, Numbered, agendas_in, written_names, written_numbers,
};
use typeslides_registry::{PRESENTATION_COMPONENTS, Registry};

/// The contents slide: an agenda, a sentence with a footnote and a reference to the summary
/// slide, and the slide's footnotes.
const CONTENTS: &str = r#"import { Agenda, Footnote, Footnotes, Slide, SlideRef, TextBox, Title } from "@typeslides/components";

export default function Contents() {
  return (
    <Slide layout="title-content" key="contents">
      <Title>차례</Title>
      <Agenda key="agenda" name="agenda" frame={{ x: "1.27cm", y: "4.45cm", width: "12cm", height: "6cm" }} numbered pageNumbers />
      <TextBox key="note" name="note" frame={{ x: "14cm", y: "4.45cm", width: "16cm", height: "3cm" }}>
        매출은 12% 늘었다<Footnote id="filings">2025 사업보고서</Footnote> 요약은 <SlideRef key="ref" to="summary" format="{n}쪽 {title}" />
      </TextBox>
      <Footnotes key="notes" name="notes" frame={{ x: "1.27cm", y: "16cm", width: "30cm", height: "2cm" }} size="10pt" />
    </Slide>
  );
}
"#;

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

/// The quarterly deck with the contents slide after its cover.
fn deck() -> Files {
    let mut files = quarterly();
    files.insert("slides/contents.tsx".into(), CONTENTS.as_bytes().to_vec());
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";",
        "import Summary from \"./slides/summary\";\nimport Contents from \"./slides/contents\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        "<Cover />",
        "<Cover />\n      <Contents />",
    );
    files
}

/// The XML of each slide part of `files` exported, by part name.
fn slides(files: &Files) -> Vec<(String, String)> {
    slides_in(files, None)
}

/// [`slides`], laid out and fitted with `fonts`.
fn slides_in(files: &Files, fonts: Option<&Arc<AppFonts>>) -> Vec<(String, String)> {
    let bytes = export_pptx(files, ENTRY, fonts).unwrap_or_else(|e| panic!("{e}"));
    let package = typeslides_pptx::read(&bytes).unwrap();
    assert!(package.findings.is_empty(), "{:?}", package.findings);
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut names: Vec<String> = zip
        .file_names()
        .map(|n| n.unwrap().into_owned())
        .filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))
        .collect();
    names.sort_by_key(|n| {
        n.trim_start_matches("ppt/slides/slide")
            .trim_end_matches(".xml")
            .parse::<u32>()
            .unwrap()
    });
    names
        .into_iter()
        .map(|name| {
            let mut text = String::new();
            zip.by_name(&name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            (name, text)
        })
        .collect()
}

/// The XML of the slide holding `marker`.
fn slide_with(files: &Files, marker: &str) -> String {
    slides(files)
        .into_iter()
        .map(|(_, xml)| xml)
        .find(|xml| xml.contains(marker))
        .unwrap_or_else(|| panic!("no slide holds {marker:?}"))
}

/// The texts of the runs of the shape named `name` in a slide's XML, each with whether it
/// is bold and its baseline, by paragraph.
fn shape_runs(xml: &str, name: &str) -> Vec<Vec<(String, bool, Option<String>)>> {
    let doc = roxmltree::Document::parse(xml).unwrap();
    let shape = doc
        .descendants()
        .filter(|n| n.has_tag_name("sp"))
        .find(|sp| {
            sp.descendants()
                .any(|n| n.has_tag_name("cNvPr") && n.attribute("name") == Some(name))
        })
        .unwrap_or_else(|| panic!("no shape {name:?}"));
    shape
        .descendants()
        .filter(|n| n.has_tag_name("p"))
        .map(|p| {
            p.children()
                .filter(|r| r.has_tag_name("r"))
                .map(|r| {
                    let pr = r.children().find(|c| c.has_tag_name("rPr"));
                    let text = r
                        .children()
                        .find(|c| c.has_tag_name("t"))
                        .and_then(|t| t.text())
                        .unwrap_or_default()
                        .to_string();
                    let bold = pr.and_then(|p| p.attribute("b")) == Some("1");
                    let baseline = pr.and_then(|p| p.attribute("baseline")).map(str::to_string);
                    (text, bold, baseline)
                })
                .collect()
        })
        .collect()
}

/// The run of `xml` whose text is `shown`: the color it states and whether it is a link.
fn run_of(xml: &str, shown: &str) -> (Option<String>, bool) {
    let doc = roxmltree::Document::parse(xml).unwrap();
    let run = doc
        .descendants()
        .filter(|n| n.has_tag_name("r"))
        .find(|r| {
            r.children()
                .any(|c| c.has_tag_name("t") && c.text() == Some(shown))
        })
        .unwrap_or_else(|| panic!("no run says {shown:?}: {xml}"));
    let color = run
        .descendants()
        .find(|n| n.has_tag_name("srgbClr"))
        .and_then(|n| n.attribute("val"))
        .map(str::to_string);
    let link = run.descendants().any(|n| n.has_tag_name("hlinkClick"));
    (color, link)
}

/// What the properties of the run of `xml` whose text is `shown` state as attributes.
fn stated(xml: &str, shown: &str) -> BTreeMap<String, String> {
    let doc = roxmltree::Document::parse(xml).unwrap();
    doc.descendants()
        .filter(|n| n.has_tag_name("r"))
        .find(|r| {
            r.children()
                .any(|c| c.has_tag_name("t") && c.text() == Some(shown))
        })
        .unwrap_or_else(|| panic!("no run says {shown:?}: {xml}"))
        .children()
        .filter(|c| c.has_tag_name("rPr"))
        .flat_map(|pr| pr.attributes())
        .map(|a| (a.name().to_string(), a.value().to_string()))
        .collect()
}

fn texts(runs: &[(String, bool, Option<String>)]) -> String {
    runs.iter().map(|r| r.0.as_str()).collect()
}

#[test]
fn the_agenda_lists_the_sections_with_the_current_one_bold_numbered_and_paged() {
    let xml = slide_with(&deck(), "차례");
    let runs = shape_runs(&xml, "agenda");
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(texts(&runs[0]), "개요\t1");
    assert_eq!(texts(&runs[1]), "실적\t3");
    assert!(runs[0].iter().all(|r| r.1), "the current section is bold");
    assert!(runs[1].iter().all(|r| !r.1), "another section is not");
    assert!(
        xml.contains("buAutoNum") && xml.contains("arabicPeriod"),
        "numbered"
    );
}

#[test]
fn a_footnote_is_its_raised_number_and_the_slide_lists_it() {
    let xml = slide_with(&deck(), "차례");
    let note = shape_runs(&xml, "note");
    let mark = note[0].iter().find(|r| r.0 == "1").expect("the mark");
    assert_eq!(mark.2.as_deref(), Some("30000"), "raised");
    assert!(
        !texts(&note[0]).contains("사업보고서"),
        "the text is not inline"
    );
    let notes = shape_runs(&xml, "notes");
    assert_eq!(notes.len(), 1);
    assert_eq!(texts(&notes[0]), "1 2025 사업보고서");
    assert_eq!(notes[0][0].2.as_deref(), Some("30000"));
}

#[test]
fn a_slide_reference_writes_the_number_and_title_and_jumps_there() {
    let xml = slide_with(&deck(), "차례");
    let note = shape_runs(&xml, "note");
    assert!(
        texts(&note[0]).ends_with("8쪽 요약"),
        "{:?}",
        texts(&note[0])
    );
    assert!(xml.contains("ppaction://hlinksldjump"));
}

/// The deck whose footnote and slide reference state how they look.
fn looking() -> Files {
    let mut files = deck();
    edit(
        &mut files,
        "slides/contents.tsx",
        "<Footnote id=\"filings\">",
        "<Footnote id=\"filings\" size=\"14pt\" bold rPr={{ spc: \"1pt\" }}>",
    );
    edit(
        &mut files,
        "slides/contents.tsx",
        "<SlideRef key=\"ref\"",
        "<SlideRef key=\"ref\" italic size=\"14pt\" fill=\"#1F4E79\" rPr={{ spc: \"1pt\" }}",
    );
    files
}

#[test]
fn a_footnote_and_a_slide_reference_take_a_run_s_look_beside_what_they_write() {
    let files = looking();
    let xml = slide_with(&files, "차례");
    let of = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    };
    assert_eq!(
        stated(&xml, "1"),
        of(&[
            ("sz", "1400"),
            ("b", "1"),
            ("spc", "100"),
            ("baseline", "30000")
        ])
    );
    assert_eq!(
        stated(&xml, "8쪽 요약"),
        of(&[("sz", "1400"), ("i", "1"), ("spc", "100")])
    );
    assert_eq!(run_of(&xml, "8쪽 요약"), (Some("1F4E79".to_string()), true));
}

#[test]
fn a_component_that_styles_its_text_styles_the_footnote_and_the_reference_in_it() {
    let mut files = deck();
    edit(
        &mut files,
        "slides/contents.tsx",
        "<Footnotes",
        "<SourceNote size=\"9pt\" name=\"origin\" frame={{ x: \"20cm\", y: \"15cm\", width: \"10cm\", height: \"1cm\" }}>Filed<Footnote id=\"filings\">Company filings</Footnote>, see <SlideRef to=\"summary\" bold /></SourceNote>\n      <Footnotes",
    );
    edit(
        &mut files,
        "slides/contents.tsx",
        "SlideRef,",
        "SlideRef, SourceNote,",
    );
    let xml = slide_with(&files, "차례");
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let named = doc
        .descendants()
        .find(|n| n.has_tag_name("cNvPr") && n.attribute("name") == Some("origin"))
        .and_then(|n| n.ancestors().find(|a| a.has_tag_name("sp")))
        .unwrap_or_else(|| panic!("{xml}"));
    let runs: Vec<(Option<&str>, Option<&str>, Option<&str>)> = named
        .descendants()
        .filter(|n| n.has_tag_name("rPr"))
        .map(|pr| {
            (
                pr.attribute("sz"),
                pr.attribute("baseline"),
                pr.attribute("b"),
            )
        })
        .collect();
    assert_eq!(
        runs,
        [
            (Some("900"), None, None),
            (Some("900"), Some("30000"), None),
            (Some("900"), None, None),
            (Some("900"), None, Some("1")),
        ]
    );
}

#[test]
fn a_reference_to_no_slide_is_red_whatever_fill_it_states() {
    let mut files = looking();
    edit(
        &mut files,
        "slides/contents.tsx",
        "to=\"summary\"",
        "to=\"sumary\"",
    );
    let xml = slide_with(&files, "차례");
    assert_eq!(
        run_of(&xml, "#No such slide"),
        (Some("C42B1C".to_string()), false)
    );
    assert_eq!(
        stated(&xml, "#No such slide").get("sz").map(String::as_str),
        Some("1400")
    );
}

#[test]
fn a_slide_reference_takes_no_link_and_no_text_of_a_run() {
    for (stating, prop) in [("href=\"https://example.com\"", "href"), ("t=\"7\"", "t")] {
        let mut files = deck();
        edit(
            &mut files,
            "slides/contents.tsx",
            "<SlideRef key=\"ref\"",
            &format!("<SlideRef key=\"ref\" {stating}"),
        );
        let Err(DocError::Model(found)) = build(&files, ENTRY, None) else {
            panic!("{prop} is taken");
        };
        let d = found
            .iter()
            .find(|d| d.code == Code::PropUnknown)
            .unwrap_or_else(|| panic!("{found:?}"));
        assert_eq!(d.prop.as_deref(), Some(prop));
    }
    // A size written as a bare number is reported as a run's is.
    let mut files = deck();
    edit(
        &mut files,
        "slides/contents.tsx",
        "<SlideRef key=\"ref\"",
        "<R size={14}>7</R><SlideRef key=\"ref\" size={14}",
    );
    edit(
        &mut files,
        "slides/contents.tsx",
        "import { ",
        "import { R, ",
    );
    let Err(DocError::Model(found)) = build(&files, ENTRY, None) else {
        panic!("a bare size is taken");
    };
    let bare: Vec<_> = found
        .iter()
        .filter(|d| d.code == Code::UnitMissing)
        .map(|d| (d.prop.as_deref(), d.message.as_str()))
        .collect();
    assert_eq!(bare.len(), 2, "{found:?}");
    assert_eq!(bare[0], bare[1]);
}

#[test]
fn numbers_start_at_the_first_slide_number_and_count_hidden_slides() {
    let mut files = deck();
    edit(
        &mut files,
        "deck.tsx",
        "<Presentation slideSize",
        "<Presentation firstSlideNum={0} slideSize",
    );
    edit(
        &mut files,
        "slides/results.tsx",
        "key=\"results\"",
        "key=\"results\" hidden",
    );
    let xml = slide_with(&files, "차례");
    let runs = shape_runs(&xml, "agenda");
    assert_eq!(texts(&runs[0]), "개요\t0");
    assert_eq!(texts(&runs[1]), "실적\t2");
    assert!(texts(&shape_runs(&xml, "note")[0]).ends_with("7쪽 요약"));
}

#[test]
fn footnotes_of_one_id_or_text_share_a_number_and_the_source_list_holds_them_all() {
    let mut files = deck();
    edit(
        &mut files,
        "slides/summary.tsx",
        "<Title>요약</Title>",
        "<Title>요약</Title>\n      <TextBox key=\"cite\" name=\"cite\" frame={{ x: \"1cm\", y: \"13cm\", width: \"10cm\", height: \"1cm\" }}>재고<Footnote>내부 집계</Footnote> 매출<Footnote id=\"filings\">다른 글자</Footnote></TextBox>\n      <SourceList key=\"sources\" name=\"sources\" title=\"출처\" frame={{ x: \"12cm\", y: \"13cm\", width: \"10cm\", height: \"2cm\" }} />",
    );
    edit(
        &mut files,
        "slides/summary.tsx",
        "import { BulletList,",
        "import { Footnote, SourceList, TextBox, BulletList,",
    );
    let xml = slide_with(&files, "재고");
    let cite = shape_runs(&xml, "cite");
    let marks: Vec<&str> = cite[0]
        .iter()
        .filter(|r| r.2.is_some())
        .map(|r| r.0.as_str())
        .collect();
    assert_eq!(
        marks,
        ["2", "1"],
        "a new text is 2, the id of the contents slide 1"
    );
    let sources = shape_runs(&xml, "sources");
    assert_eq!(texts(&sources[0]), "출처");
    assert!(sources[0][0].1, "the title is bold");
    assert_eq!(texts(&sources[1]), "1 2025 사업보고서");
    assert_eq!(texts(&sources[2]), "2 내부 집계");
}

/// The deck whose summary slide cites the contents slide's source with its text, and lists
/// every source under a title.
fn cited() -> Files {
    let mut files = deck();
    edit(
        &mut files,
        "slides/summary.tsx",
        "<Title>요약</Title>",
        "<Title>요약</Title>\n      <TextBox key=\"cite\" name=\"cite\" frame={{ x: \"1cm\", y: \"13cm\", width: \"10cm\", height: \"1cm\" }}>재고<Footnote>내부 집계</Footnote> 매출<Footnote id=\"filings\">2025 사업보고서</Footnote></TextBox>\n      <SourceList key=\"sources\" name=\"sources\" title=\"출처\" frame={{ x: \"12cm\", y: \"13cm\", width: \"10cm\", height: \"2cm\" }} />",
    );
    edit(
        &mut files,
        "slides/summary.tsx",
        "import { BulletList,",
        "import { Footnote, SourceList, TextBox, BulletList,",
    );
    files
}

#[test]
fn the_text_of_an_id_is_the_first_one_its_footnotes_state() {
    let mut files = cited();
    // The contents slide's footnote, the first of its id, states no text.
    edit(
        &mut files,
        "slides/contents.tsx",
        "<Footnote id=\"filings\">2025 사업보고서</Footnote>",
        "<Footnote id=\"filings\" />",
    );
    let notes = shape_runs(&slide_with(&files, "차례"), "notes");
    assert_eq!(texts(&notes[0]), "1 2025 사업보고서");
    let sources = shape_runs(&slide_with(&files, "재고"), "sources");
    assert_eq!(texts(&sources[1]), "1 2025 사업보고서");
    assert_eq!(texts(&sources[2]), "2 내부 집계");
}

/// Where the shape named `name` of a slide's XML stands: its top and its height, EMU.
fn stands(xml: &str, name: &str) -> (i64, i64) {
    let doc = roxmltree::Document::parse(xml).unwrap();
    let shape = doc
        .descendants()
        .filter(|n| n.has_tag_name("sp"))
        .find(|sp| {
            sp.descendants()
                .any(|n| n.has_tag_name("cNvPr") && n.attribute("name") == Some(name))
        })
        .unwrap_or_else(|| panic!("no shape {name:?}"));
    // A shape's extension list has elements named `ext` as well: only the transform states a size.
    let transform = shape
        .descendants()
        .find(|n| n.has_tag_name("xfrm"))
        .unwrap_or_else(|| panic!("no transform of {name:?}: {xml}"));
    let of = |tag: &str, attribute: &str| {
        transform
            .children()
            .find(|n| n.has_tag_name(tag))
            .and_then(|n| n.attribute(attribute))
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| panic!("no {attribute} of {tag}"))
    };
    (of("off", "y"), of("ext", "cy"))
}

/// A `Footnotes` whose shape is fitted to its text from the bottom keeps its lower edge and
/// grows upward by a line for each footnote.
#[test]
fn a_footnote_list_fitted_from_the_bottom_grows_upward() {
    const CM: i64 = 360_000;
    let fonts = common::app_fonts();
    let mut files = deck();
    edit(
        &mut files,
        "slides/contents.tsx",
        "frame={{ x: \"1.27cm\", y: \"16cm\", width: \"30cm\", height: \"2cm\" }} size=\"10pt\"",
        "frame={{ x: \"1.27cm\", y: \"17cm\", width: \"30cm\", height: \"1cm\" }} size=\"10pt\" shape={{ autofit: \"shape\", body: { anchor: \"b\" } }}",
    );
    let placed = |files: &Files| {
        let xml = slides_in(files, Some(&fonts))
            .into_iter()
            .map(|(_, xml)| xml)
            .find(|xml| xml.contains("차례"))
            .expect("the contents slide");
        stands(&xml, "notes")
    };
    let mut heights = Vec::new();
    for source in ["내부 집계", "CRM 집계"] {
        let (top, height) = placed(&files);
        assert!((top + height - 18 * CM).abs() <= 2, "{top} {height}");
        heights.push(height);
        edit(
            &mut files,
            "slides/contents.tsx",
            " 요약은",
            &format!("<Footnote>{source}</Footnote> 요약은"),
        );
    }
    let (top, height) = placed(&files);
    assert!((top + height - 18 * CM).abs() <= 2, "{top} {height}");
    heights.push(height);
    let lines: Vec<i64> = heights.windows(2).map(|h| h[1] - h[0]).collect();
    // A line of 10 pt text stands 10 to 20 pt under the one before.
    for line in lines {
        assert!((127_000..254_000).contains(&line), "{heights:?}");
    }
}

/// The first element of `component` under `node`.
fn first_of<'t>(node: &'t Node, component: &str) -> Option<&'t Node> {
    if node.component == component {
        return Some(node);
    }
    node.children.iter().find_map(|c| match c {
        Child::Node(n) => first_of(n, component),
        Child::Text(_) => None,
    })
}

/// The numbers `written_numbers` answers are the characters the exported slides show there.
#[test]
fn the_numbers_a_structure_component_writes_stand_where_they_are_said_to() {
    let files = cited();
    let tree = evaluate(&files, ENTRY).unwrap().root;
    let structure = DeckStructure::of(&Registry::new(&PRESENTATION_COMPONENTS), &tree);
    let contents = slide_with(&files, "차례");
    let summary = slide_with(&files, "재고");
    for (component, xml, name, here, numbers) in [
        (
            "Agenda",
            &contents,
            "agenda",
            "contents",
            vec![
                (0, "1", Numbered::Section(0)),
                (1, "3", Numbered::Section(1)),
            ],
        ),
        (
            "Footnotes",
            &contents,
            "notes",
            "contents",
            vec![(0, "1", Numbered::Footnote(1))],
        ),
        (
            "SourceList",
            &summary,
            "sources",
            "summary",
            vec![
                (1, "1", Numbered::Footnote(1)),
                (2, "2", Numbered::Footnote(2)),
            ],
        ),
    ] {
        let call = first_of(&tree, component).unwrap_or_else(|| panic!("no {component}"));
        let shown: Vec<String> = shape_runs(xml, name).iter().map(|p| texts(p)).collect();
        let found = written_numbers(call, &structure, Some(here));
        let found: Vec<(usize, String, Numbered)> = found
            .into_iter()
            .map(|n| {
                let chars = shown[n.paragraph].chars();
                let text = chars.skip(n.chars.start).take(n.chars.len()).collect();
                (n.paragraph, text, n.of)
            })
            .collect();
        let expected: Vec<(usize, String, Numbered)> = numbers
            .into_iter()
            .map(|(p, text, of)| (p, text.to_string(), of))
            .collect();
        assert_eq!(found, expected, "{component}: {shown:?}");
    }
    // An agenda without slide numbers writes none, nor does an element of another kind.
    let mut plain = files.clone();
    edit(
        &mut plain,
        "slides/contents.tsx",
        " numbered pageNumbers",
        "",
    );
    let tree = evaluate(&plain, ENTRY).unwrap().root;
    for component in ["Agenda", "Footnote", "SlideRef"] {
        let call = first_of(&tree, component).unwrap_or_else(|| panic!("no {component}"));
        assert_eq!(written_numbers(call, &structure, Some("contents")), []);
    }
}

/// The names `written_names` answers are the characters the exported agenda shows there, beside
/// their numbers or alone.
#[test]
fn the_section_names_an_agenda_writes_stand_where_they_are_said_to() {
    let numbered = cited();
    let mut plain = numbered.clone();
    edit(
        &mut plain,
        "slides/contents.tsx",
        " numbered pageNumbers",
        "",
    );
    for files in [numbered, plain] {
        let tree = evaluate(&files, ENTRY).unwrap().root;
        let structure = DeckStructure::of(&Registry::new(&PRESENTATION_COMPONENTS), &tree);
        let xml = slide_with(&files, "차례");
        let shown: Vec<String> = shape_runs(&xml, "agenda")
            .iter()
            .map(|p| texts(p))
            .collect();
        let found: Vec<(usize, String)> =
            written_names(first_of(&tree, "Agenda").unwrap(), &structure)
                .into_iter()
                .map(|n| {
                    let chars = shown[n.paragraph].chars();
                    let text = chars.skip(n.chars.start).take(n.chars.len()).collect();
                    (n.section, text)
                })
                .collect();
        let named: Vec<(usize, String)> = structure
            .sections
            .iter()
            .map(|s| s.name.clone())
            .enumerate()
            .collect();
        assert_eq!(found, named, "{shown:?}");
        let list = first_of(&tree, "SourceList").unwrap();
        assert_eq!(written_names(list, &structure), []);
    }
}

/// The agendas are counted by the slide they stand on.
#[test]
fn the_structure_counts_the_agendas_of_a_slide() {
    let files = cited();
    let tree = evaluate(&files, ENTRY).unwrap().root;
    let structure = DeckStructure::of(&Registry::new(&PRESENTATION_COMPONENTS), &tree);
    let counted: Vec<(&str, usize)> = structure
        .slides
        .iter()
        .filter(|s| s.agendas > 0)
        .map(|s| (s.key.as_str(), s.agendas))
        .collect();
    assert_eq!(counted, [("contents", 1)]);
    assert_eq!(agendas_in(&tree).len(), 1);
}

/// The contents and summary slides in a deck with no sections, whose root grandchildren are
/// the slides' elements.
fn unsectioned() -> Files {
    let mut files = quarterly();
    files.insert("slides/contents.tsx".into(), CONTENTS.as_bytes().to_vec());
    files.insert(
        ENTRY.into(),
        br#"import { Presentation } from "@typeslides/components";
import { CorporateMaster } from "./masters/corporate";
import Contents from "./slides/contents";
import Summary from "./slides/summary";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <CorporateMaster />
    <Contents />
    <Summary />
  </Presentation>
);
"#
        .to_vec(),
    );
    files
}

#[test]
fn a_deck_with_no_sections_has_an_empty_agenda() {
    let files = unsectioned();
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        built
            .diagnostics
            .iter()
            .all(|d| d.code != Code::FootnoteUnplaced),
        "{:?}",
        built.diagnostics
    );
    let xml = slide_with(&files, "차례");
    assert!(shape_runs(&xml, "agenda").is_empty());
    assert!(texts(&shape_runs(&xml, "note")[0]).ends_with("2쪽 요약"));
}

#[test]
fn a_slide_whose_footnotes_are_shown_nowhere_is_footnote_unplaced() {
    let mut files = deck();
    edit(
        &mut files,
        "slides/contents.tsx",
        "      <Footnotes key=\"notes\" name=\"notes\" frame={{ x: \"1.27cm\", y: \"16cm\", width: \"30cm\", height: \"2cm\" }} size=\"10pt\" />\n",
        "",
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let found: Vec<_> = built
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::FootnoteUnplaced)
        .collect();
    assert_eq!(found.len(), 1, "{:?}", built.diagnostics);
    assert!(found[0].message.contains("\"contents\""));
    let at = found[0].source.as_ref().expect("at the slide");
    assert_eq!(at.file, "slides/contents.tsx");
    // A SourceList anywhere in the deck shows them.
    edit(
        &mut files,
        "slides/summary.tsx",
        "<Title>요약</Title>",
        "<Title>요약</Title>\n      <SourceList key=\"sources\" name=\"sources\" frame={{ x: \"12cm\", y: \"13cm\", width: \"10cm\", height: \"2cm\" }} />",
    );
    edit(
        &mut files,
        "slides/summary.tsx",
        "import { BulletList,",
        "import { SourceList, BulletList,",
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        built
            .diagnostics
            .iter()
            .all(|d| d.code != Code::FootnoteUnplaced),
        "{:?}",
        built.diagnostics
    );
}

/// What `files` build with of the references to no slide.
fn dangling(built: &Built) -> Vec<&Diagnostic> {
    built
        .diagnostics
        .iter()
        .map(Arc::as_ref)
        .filter(|d| d.code == Code::ReferenceDangling)
        .collect()
}

/// The deck declaring Korean for its text.
fn in_korean(files: &mut Files) {
    edit(
        files,
        "deck.tsx",
        "tags={{ owner: \"finance\" }}",
        "tags={{ owner: \"finance\" }} defaultTextStyle={{ defPPr: { defRPr: { lang: \"ko-KR\" } } }}",
    );
}

#[test]
fn a_slide_reference_to_no_slide_is_an_error_at_its_to_the_deck_is_built_with() {
    let mut files = deck();
    edit(
        &mut files,
        "slides/contents.tsx",
        "to=\"summary\"",
        "to=\"sumary\"",
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let found = dangling(&built);
    let [d] = found[..] else {
        panic!("reported once, at the call: {:?}", built.diagnostics);
    };
    assert!(d.is_error());
    assert_eq!(d.prop.as_deref(), Some("to"));
    assert_eq!(d.expected.first().map(String::as_str), Some("summary"));
    assert_eq!(
        d.source.as_ref().map(|s| s.file.as_str()),
        Some("slides/contents.tsx")
    );
    // Another error beside it keeps the deck from being built, and both are reported.
    edit(
        &mut files,
        "slides/results.tsx",
        "layout=\"title-content\"",
        "layout=\"no-layout\"",
    );
    let Err(DocError::Model(found)) = build(&files, ENTRY, None) else {
        panic!("a layout the deck does not have fails the build");
    };
    for code in [Code::LayoutUnknown, Code::ReferenceDangling] {
        assert!(found.iter().any(|d| d.code == code), "{code:?}: {found:?}");
    }
}

#[test]
fn a_reference_to_no_slide_says_so_in_red_in_the_deck_s_language_and_jumps_nowhere() {
    let mut files = deck();
    edit(
        &mut files,
        "slides/contents.tsx",
        "to=\"summary\"",
        "to=\"sumary\"",
    );
    let red = (Some("C42B1C".to_string()), false);
    let xml = slide_with(&files, "차례");
    assert_eq!(run_of(&xml, "#No such slide"), red);
    in_korean(&mut files);
    let xml = slide_with(&files, "차례");
    assert_eq!(run_of(&xml, "#참조 없음"), red);
}

#[test]
fn a_slide_leaving_the_deck_and_coming_back_builds_the_slide_that_refers_to_it() {
    let fonts = common::app_fonts();
    let mut files = deck();
    in_korean(&mut files);
    let mut memo = first(&files, &fonts);
    let whole = files.clone();
    edit(&mut files, "deck.tsx", "      <Summary />\n", "");
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 1,
            reused: SLIDES - 2,
            expanded: 1
        },
        "the contents slide alone"
    );
    let note = |files: &Files| texts(&shape_runs(&slide_with(files, "차례"), "note")[0]);
    assert!(note(&files).ends_with("#참조 없음"), "{:?}", note(&files));
    // The language is one of the values the reference read.
    let mut english = files.clone();
    edit(&mut english, "deck.tsx", "ko-KR", "en-US");
    step(&mut memo, &english, &fonts, &changed(&["deck.tsx"]));
    step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    // The slide is back, and so is the number.
    let did = step(&mut memo, &whole, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 2,
            reused: SLIDES - 2,
            expanded: 2
        },
        "the slide that came back and the contents slide"
    );
    assert!(note(&whole).ends_with("8쪽 요약"), "{:?}", note(&whole));
}

fn changed(paths: &[&str]) -> Changed {
    Changed::Files(
        paths
            .iter()
            .map(|p| (*p).to_string())
            .collect::<BTreeSet<_>>(),
    )
}

fn same(a: &Result<Built, DocError>, b: &Result<Built, DocError>) -> bool {
    match (a, b) {
        (Ok(a), Ok(b)) => a == b,
        (Err(DocError::Model(a)), Err(DocError::Model(b))) => a == b,
        _ => false,
    }
}

/// What one memoized build did: slides written and taken, root grandchildren expanded.
#[derive(Debug, PartialEq, Eq)]
struct Did {
    built: u64,
    reused: u64,
    expanded: u64,
}

/// Builds `files` through `memo`, checks the build equals the full build, and answers what
/// it did.
fn step(memo: &mut Memo, files: &Files, fonts: &Arc<AppFonts>, changed: &Changed) -> Did {
    let before: Work = memo.work();
    let slides_before = common::slides_work(memo);
    let kept = memo.build(files, ENTRY, Some(fonts), changed);
    let full = build(files, ENTRY, Some(fonts));
    assert!(
        same(&kept, &full),
        "the memoized build differs from the full build:\n{:#?}\n{:#?}",
        kept.as_ref()
            .map(|b| &b.diagnostics)
            .map_err(|e| e.to_string()),
        full.as_ref()
            .map(|b| &b.diagnostics)
            .map_err(|e| e.to_string()),
    );
    let kept = memo
        .part_memo::<SlidesMemo>()
        .and_then(SlidesMemo::structure)
        .expect("the memo keeps the structure of its last build");
    let tree = evaluate(files, ENTRY).unwrap().root;
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    assert_eq!(*kept, DeckStructure::of(&registry, &tree));
    let after = memo.work();
    let slides_after = common::slides_work(memo);
    Did {
        built: after.parts.parts_built - before.parts.parts_built,
        reused: after.parts.parts_reused - before.parts.parts_reused,
        expanded: slides_after.subtrees_expanded - slides_before.subtrees_expanded,
    }
}

fn first(files: &Files, fonts: &Arc<AppFonts>) -> Memo {
    let mut memo = Memo::default();
    step(&mut memo, files, fonts, &Changed::All);
    memo
}

/// The deck's slides: the quarterly deck's seven and the contents slide.
const SLIDES: u64 = 8;

#[test]
fn a_text_edit_that_changes_no_structure_builds_its_slide_alone() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    edit(
        &mut files,
        "slides/results.tsx",
        "신규 고객 수 증가",
        "신규 고객 수 크게 증가",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/results.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 1,
            reused: SLIDES - 1,
            expanded: 1
        },
        "the contents slide is taken"
    );
}

#[test]
fn a_title_edit_builds_the_slide_and_the_slides_that_read_its_title() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/summary.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 2,
            reused: SLIDES - 2,
            expanded: 2
        }
    );
    assert!(texts(&shape_runs(&slide_with(&files, "차례"), "note")[0]).ends_with("8쪽 요약 정리"));
}

#[test]
fn a_section_rename_builds_the_slides_whose_agenda_reads_it() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    edit(
        &mut files,
        "deck.tsx",
        "name=\"실적\"",
        "name=\"분기 실적\"",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 1,
            reused: SLIDES - 1,
            expanded: 1
        }
    );
}

#[test]
fn a_reorder_builds_the_slides_whose_numbers_or_sections_they_read_changed() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    // The summary slide moves before the results: its number changes, which the contents
    // slide's reference reads. The second section's first slide number stays 3, so its
    // agenda reads what it read before, and no other slide reads either.
    edit(&mut files, "deck.tsx", "      <Summary />\n", "");
    edit(
        &mut files,
        "deck.tsx",
        "<Results />",
        "<Summary />\n      <Results />",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 1,
            reused: SLIDES - 1,
            expanded: 1
        }
    );
    assert!(texts(&shape_runs(&slide_with(&files, "차례"), "note")[0]).ends_with("3쪽 요약"));
}

#[test]
fn a_footnote_added_builds_its_slide_and_the_slides_that_list_the_footnotes() {
    let fonts = common::app_fonts();
    let mut files = deck();
    edit(
        &mut files,
        "slides/summary.tsx",
        "<Title>요약</Title>",
        "<Title>요약</Title>\n      <SourceList key=\"sources\" name=\"sources\" frame={{ x: \"12cm\", y: \"13cm\", width: \"10cm\", height: \"2cm\" }} />\n      <TextBox key=\"cite\" name=\"cite\" frame={{ x: \"1cm\", y: \"13cm\", width: \"10cm\", height: \"1cm\" }}>재고</TextBox>",
    );
    edit(
        &mut files,
        "slides/summary.tsx",
        "import { BulletList,",
        "import { Footnote, SourceList, TextBox, BulletList,",
    );
    let mut memo = first(&files, &fonts);
    // A footnote on the results slide, before the summary: the contents slide's footnotes
    // keep their numbers, the summary slide's source list gains a line.
    edit(
        &mut files,
        "slides/results.tsx",
        "<P level={1}>신규 고객 수 증가</P>",
        "<P level={1}>신규 고객 수 증가<Footnote>CRM 집계</Footnote></P>",
    );
    edit(
        &mut files,
        "slides/results.tsx",
        "import { Comment,",
        "import { Footnote, Comment,",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/results.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 2,
            reused: SLIDES - 2,
            expanded: 2
        }
    );
    let xml = slide_with(&files, "재고");
    let sources = shape_runs(&xml, "sources");
    assert_eq!(texts(&sources[1]), "2 CRM 집계");
}

#[test]
fn in_a_deck_with_no_sections_a_title_edit_builds_the_slides_that_read_it_alone() {
    let fonts = common::app_fonts();
    let mut files = unsectioned();
    let mut memo = first(&files, &fonts);
    edit(
        &mut files,
        "slides/summary.tsx",
        "items={[\"매출 12% 증가\"",
        "items={[\"매출 13% 증가\"",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/summary.tsx"]));
    assert_eq!(
        (did.built, did.reused),
        (1, 1),
        "the contents slide is taken"
    );
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/summary.tsx"]));
    assert_eq!(
        (did.built, did.reused),
        (2, 0),
        "the reference reads the title"
    );
    // The summary slide put first: the reference's number changes.
    edit(
        &mut files,
        ENTRY,
        "    <Contents />\n    <Summary />",
        "    <Summary />\n    <Contents />",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&[ENTRY]));
    assert_eq!((did.built, did.reused), (1, 1));
    assert!(texts(&shape_runs(&slide_with(&files, "차례"), "note")[0]).ends_with("1쪽 요약 정리"));
}

#[test]
fn an_agenda_reads_the_first_slide_numbers_only_where_it_writes_them() {
    let fonts = common::app_fonts();
    for (page_numbers, built) in [(true, 2), (false, 1)] {
        let mut files = deck();
        // The contents slide without its reference, whose number a slide put before the
        // summary would change.
        edit(
            &mut files,
            "slides/contents.tsx",
            " 요약은 <SlideRef key=\"ref\" to=\"summary\" format=\"{n}쪽 {title}\" />",
            "",
        );
        if !page_numbers {
            edit(
                &mut files,
                "slides/contents.tsx",
                " numbered pageNumbers",
                " numbered",
            );
        }
        let mut memo = first(&files, &fonts);
        // A slide put after the contents slide: the second section's first slide number moves.
        let with = with_extra(&files);
        let did = step(
            &mut memo,
            &with,
            &fonts,
            &changed(&["deck.tsx", "slides/extra.tsx"]),
        );
        assert_eq!(did.built, built, "page numbers {page_numbers}: {did:?}");
    }
}

/// `files` with a slide keyed `extra` after the contents slide, in the first section.
fn with_extra(files: &Files) -> Files {
    let mut files = files.clone();
    files.insert(
        "slides/extra.tsx".into(),
        r#"import { Slide, Title } from "@typeslides/components";

export default function Extra() {
  return (
    <Slide layout="title-content" key="extra">
      <Title>추가</Title>
    </Slide>
  );
}
"#
        .as_bytes()
        .to_vec(),
    );
    edit(
        &mut files,
        "deck.tsx",
        "import Contents from \"./slides/contents\";",
        "import Contents from \"./slides/contents\"; import Extra from \"./slides/extra\";",
    );
    edit(
        &mut files,
        "deck.tsx",
        "<Contents />",
        "<Contents /><Extra />",
    );
    files
}

#[test]
fn a_footnote_off_the_slides_text_is_child_not_allowed() {
    let mut files = deck();
    edit(
        &mut files,
        "slides/results.tsx",
        "<P>전년 대비 수치를 먼저 말한다.</P>",
        "<P>전년 대비 수치를 먼저 말한다.<Footnote>메모</Footnote></P>",
    );
    edit(
        &mut files,
        "slides/results.tsx",
        "import { Comment,",
        "import { Footnote, Comment,",
    );
    let Err(DocError::Model(found)) = build(&files, ENTRY, None) else {
        panic!("a footnote in the notes fails the build");
    };
    let d = found
        .iter()
        .find(|d| d.code == Code::ChildNotAllowed)
        .unwrap_or_else(|| panic!("{found:?}"));
    assert!(d.message.contains("Footnote"), "{}", d.message);
    assert_eq!(
        d.source.as_ref().map(|s| s.file.as_str()),
        Some("slides/results.tsx")
    );
}

/// The deck with the contents slide's agenda highlighting `section`.
fn highlighting(section: &str) -> Files {
    let mut files = deck();
    edit(
        &mut files,
        "slides/contents.tsx",
        "numbered pageNumbers />",
        &format!("highlight=\"{section}\" numbered pageNumbers />"),
    );
    files
}

fn highlight_findings(files: &Files) -> Vec<Diagnostic> {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let found = built.into_diagnostics().into_iter();
    found
        .filter(|d| d.code == Code::AgendaHighlightUnknown)
        .collect()
}

#[test]
fn an_agenda_highlight_naming_no_section_is_agenda_highlight_unknown() {
    let found = highlight_findings(&highlighting("성과"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].prop.as_deref(), Some("highlight"));
    assert_eq!(found[0].actual.as_deref(), Some("성과"));
    assert_eq!(found[0].expected, ["개요", "실적"]);
    let at = found[0].source.as_ref().expect("at the call");
    assert_eq!(at.file, "slides/contents.tsx");
    // A section's name, "current" and "none" are known, and so is the default.
    for known in ["실적", "current", "none"] {
        assert!(
            highlight_findings(&highlighting(known)).is_empty(),
            "{known}"
        );
    }
    assert!(highlight_findings(&deck()).is_empty());
}

#[test]
fn a_section_rename_and_a_highlight_edit_report_the_highlight_again_and_build_one_slide() {
    let fonts = common::app_fonts();
    let mut files = highlighting("분기 실적");
    let mut memo = first(&files, &fonts);
    assert_eq!(highlight_findings(&files).len(), 1);
    // The rename makes the highlight a section's name: the kept expansion read the names,
    // so it is expanded again and the warning goes.
    edit(
        &mut files,
        "deck.tsx",
        "name=\"실적\"",
        "name=\"분기 실적\"",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(
        did,
        Did {
            built: 1,
            reused: SLIDES - 1,
            expanded: 1
        }
    );
    assert!(highlight_findings(&files).is_empty());
    // Renaming it away again brings the warning back.
    edit(
        &mut files,
        "deck.tsx",
        "name=\"분기 실적\"",
        "name=\"연간 실적\"",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(did.built, 1);
    assert_eq!(highlight_findings(&files).len(), 1);
    // Editing the highlight builds the slide alone.
    edit(
        &mut files,
        "slides/contents.tsx",
        "highlight=\"분기 실적\"",
        "highlight=\"연간 실적\"",
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["slides/contents.tsx"]),
    );
    assert_eq!(
        did,
        Did {
            built: 1,
            reused: SLIDES - 1,
            expanded: 1
        }
    );
    assert!(highlight_findings(&files).is_empty());
}

/// The quarterly deck's master with `count` slides written in the deck module in two sections,
/// 「앞」 holding the first half and 「뒤」 the rest, and the contents slide, whose agenda numbers
/// the sections and writes their first slide numbers, last in 「뒤」.
fn sections_of(count: usize) -> Files {
    let mut files = deck();
    let slide = |i: usize| {
        format!("      <Slide layout=\"title-content\" key=\"s{i}\"><Title>{i}</Title></Slide>\n")
    };
    let half = count / 2;
    let front: String = (0..half).map(slide).collect();
    let back: String = (half..count).map(slide).collect();
    let module = format!(
        "import {{ Presentation, Section, Slide, Title }} from \"@typeslides/components\";\nimport {{ CorporateMaster }} from \"./masters/corporate\";\nimport Contents from \"./slides/contents\";\n\nexport default (\n  <Presentation slideSize={{{{ width: \"33.867cm\", height: \"19.05cm\" }}}}>\n    <CorporateMaster />\n    <Section name=\"앞\">\n{front}    </Section>\n    <Section name=\"뒤\">\n{back}      <Contents />\n    </Section>\n  </Presentation>\n);\n"
    );
    files.insert("deck.tsx".into(), module.into_bytes());
    // The contents slide without the reference to the summary slide, which this deck lacks.
    edit(
        &mut files,
        "slides/contents.tsx",
        " 요약은 <SlideRef key=\"ref\" to=\"summary\" format=\"{n}쪽 {title}\" />",
        "",
    );
    files
}

/// A slide moved inside one section changes no value the agenda shows: no slide is built, at
/// 20 and at 200 slides. A slide moved out of the first section into the second changes the
/// second section's first slide number, which the agenda writes: its slide alone is built, and
/// the moved slide, now under another section, is expanded again and taken. Every step equals
/// the full build.
#[test]
fn an_agenda_s_slide_is_built_again_only_when_a_value_it_shows_changes() {
    let fonts = common::app_fonts();
    for count in [20, 200] {
        let mut files = sections_of(count);
        let mut memo = first(&files, &fonts);
        let slides = count as u64 + 1;
        // s0 and s1 change places inside 「앞」.
        edit(
            &mut files,
            "deck.tsx",
            "<Title>0</Title></Slide>\n      <Slide layout=\"title-content\" key=\"s1\"><Title>1</Title></Slide>\n",
            "<Title>0</Title></Slide>\n",
        );
        edit(
            &mut files,
            "deck.tsx",
            "      <Slide layout=\"title-content\" key=\"s0\">",
            "      <Slide layout=\"title-content\" key=\"s1\"><Title>1</Title></Slide>\n      <Slide layout=\"title-content\" key=\"s0\">",
        );
        let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
        assert_eq!(
            did,
            Did {
                built: 0,
                reused: slides,
                expanded: 0
            },
            "{count} slides, a move inside 「앞」"
        );
        // The last slide of 「앞」 goes to the start of 「뒤」.
        let last = count / 2 - 1;
        let written = format!(
            "      <Slide layout=\"title-content\" key=\"s{last}\"><Title>{last}</Title></Slide>\n"
        );
        edit(&mut files, "deck.tsx", &written, "");
        edit(
            &mut files,
            "deck.tsx",
            "<Section name=\"뒤\">\n",
            &format!("<Section name=\"뒤\">\n{written}"),
        );
        let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
        assert_eq!(
            did,
            Did {
                built: 1,
                reused: slides - 1,
                expanded: 2
            },
            "{count} slides, a move into 「뒤」"
        );
        assert!(
            texts(&shape_runs(&slide_with(&files, "차례"), "agenda")[1])
                .ends_with(&format!("\t{}", count / 2)),
            "{count} slides"
        );
    }
}
