//! A content part related to an ink action file, the strokes drawn while a recording was made
//! (`docs/design/playback.md` 「녹음한 잉크」), keeps its relationship through the deck: read as
//! the inkAction kind, written in the literal form as `inkAction:` before the file's path, and
//! built back into the same package. A show playing the recorded times draws each stroke from
//! its own time on, in the place it has among the part's strokes.
//!
//! `testing/fixtures/recorded-ink` holds ink action files PowerPoint 16.114 for Mac saved from
//! recordings: `one-stroke.xml`, one stroke drawn 2.6 s in; `three-strokes.xml`, three strokes
//! drawn about 4.4 s apart in one recording, written as one file of three `add` actions.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use typecore_model::relationship::RelTarget;
use typeslides_doc::{ENTRY, export_pptx, import_pptx};
use typeslides_model::deck::Deck;
use typeslides_model::deck::INK_ACTION_RELATIONSHIP;
use typeslides_model::schema::p;
use typeslides_playback::{RecordedInk, SlideTimeline};
use typeslides_pptx::{disassemble, read};
use typeslides_render::{RenderOptions, render_slide, slide_ink_assets, slide_inks};

const IACT: &str = "http://schemas.microsoft.com/office/powerpoint/2014/inkAction";

/// An ink action file of one stroke, started 2643 ms into the slide.
const ACTIONS: &str = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" lengthUnit="cm" timeUnit="ms"><inkml:definitions xmlns:inkml="http://www.w3.org/2003/InkML"><inkml:context xml:id="ctx0"><inkml:inkSource xml:id="inkSrc0"><inkml:traceFormat><inkml:channel name="X" type="integer" units="cm"/><inkml:channel name="Y" type="integer" units="cm"/><inkml:channel name="T" type="integer" units="dev"/></inkml:traceFormat></inkml:inkSource></inkml:context><inkml:brush xml:id="br0"><inkml:brushProperty name="width" value="0.05292" units="cm"/><inkml:brushProperty name="height" value="0.05292" units="cm"/><inkml:brushProperty name="color" value="#FF0000"/></inkml:brush></inkml:definitions><iact:action type="add" startTime="2643"><iact:property name="dataType"/><iact:actionData xml:id="d0"><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML" xml:id="stk0" contextRef="#ctx0" brushRef="#br0">5292 5292 0, 13283 9287 40</inkml:trace></iact:actionData></iact:action></iact:actions>"##;

/// The frame of the probe deck's content part.
const PROBE_FRAME: &str = r#"<a:off x="1905000" y="1905000"/><a:ext cx="2876550" cy="1438275"/>"#;

/// A fixture file of `testing/fixtures/recorded-ink`.
fn fixture(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/fixtures/recorded-ink")
            .join(name),
    )
    .unwrap()
}

/// The timing PowerPoint 16.114 writes for a recording's stroke: an entrance at the slide's
/// start that shows the content part `2` and plays it from its start.
const TIMING: &str = r#"<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst><p:par><p:cTn id="3" fill="hold"><p:stCondLst><p:cond delay="indefinite"/><p:cond evt="onBegin" delay="0"><p:tn val="2"/></p:cond></p:stCondLst><p:childTnLst><p:par><p:cTn id="4" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="5" presetID="59" presetClass="entr" presetSubtype="0" fill="hold" nodeType="withEffect"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="2"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set><p:cmd type="call" cmd="playFrom(0.0)"><p:cBhvr><p:cTn id="7" dur="1" fill="hold"/><p:tgtEl><p:spTgt spid="2"/></p:tgtEl></p:cBhvr></p:cmd></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn><p:prevCondLst><p:cond evt="onPrev" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:prevCondLst><p:nextCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond></p:nextCondLst></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst></p:timing>"#;

/// Every part of the package `bytes`, by name.
fn parts(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = BTreeMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        out.insert(name, data);
    }
    out
}

fn text(parts: &BTreeMap<String, Vec<u8>>, name: &str) -> String {
    String::from_utf8_lossy(&parts[name]).into_owned()
}

fn replaced(s: &str, from: &str, to: &str) -> String {
    assert!(s.contains(from), "{from} in {s}");
    s.replacen(from, to, 1)
}

/// The probe deck `ink` with its first slide's content part turned into a recording's strokes
/// in the form PowerPoint 16.114 saves them: the branch requires `p14` and `iact`, the part is
/// marked as narration, its file is the ink action file `actions` related by the inkAction type
/// and its frame `frame`, and the slide's timing shows it from the slide's start.
fn recorded_ink(actions: &[u8], frame: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/first-product/ink.pptx");
    let mut parts = parts(&fs::read(path).unwrap());
    let slide = text(&parts, "ppt/slides/slide1.xml");
    let slide = replaced(
        &slide,
        r#"Requires="p14">"#,
        &format!(r#"xmlns:iact="{IACT}" Requires="p14 iact">"#),
    );
    let slide = replaced(
        &slide,
        "<p14:nvPr/>",
        r#"<p14:nvPr><p:extLst><p:ext uri="{42D2F446-02D8-4167-A562-619A0277C38B}"><p15:isNarration xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main" val="1"/></p:ext></p:extLst></p14:nvPr>"#,
    );
    let slide = replaced(&slide, "</p:clrMapOvr>", &format!("</p:clrMapOvr>{TIMING}"));
    let slide = replaced(&slide, PROBE_FRAME, frame);
    parts.insert("ppt/slides/slide1.xml".into(), slide.into_bytes());
    let rels = text(&parts, "ppt/slides/_rels/slide1.xml.rels");
    let rels = replaced(
        &rels,
        r#"Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml" Target="../ink/ink1.xml""#,
        r#"Type="http://schemas.microsoft.com/office/2011/relationships/inkAction" Target="../ink/inkAction1.xml""#,
    );
    parts.insert("ppt/slides/_rels/slide1.xml.rels".into(), rels.into_bytes());
    parts.remove("ppt/ink/ink1.xml");
    parts.insert("ppt/ink/inkAction1.xml".into(), actions.to_vec());
    let types = text(&parts, "[Content_Types].xml");
    let types = replaced(
        &types,
        r#"<Override PartName="/ppt/ink/ink1.xml" ContentType="application/inkml+xml"/>"#,
        r#"<Override PartName="/ppt/ink/inkAction1.xml" ContentType="application/vnd.ms-office.inkAction+xml"/>"#,
    );
    parts.insert("[Content_Types].xml".into(), types.into_bytes());
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in &parts {
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn a_recordings_stroke_reads_as_its_content_part_and_builds_back_to_the_same_package() {
    builds_back(ACTIONS.as_bytes(), PROBE_FRAME);
}

/// The ink action files PowerPoint saved, one stroke and three, are read and built back into
/// the same package, each file byte for byte.
#[test]
fn the_files_powerpoint_saves_build_back_byte_for_byte() {
    builds_back(&fixture("one-stroke.xml"), ONE_STROKE_FRAME);
    builds_back(&fixture("three-strokes.xml"), THREE_STROKES_FRAME);
}

/// The frames PowerPoint 16.114 saved the parts of the fixture files with: the box around their
/// strokes.
const ONE_STROKE_FRAME: &str =
    r#"<a:off x="2476440" y="2571840"/><a:ext cx="4471200" cy="2232720"/>"#;
const THREE_STROKES_FRAME: &str =
    r#"<a:off x="1363320" y="1452600"/><a:ext cx="8930160" cy="3351960"/>"#;

/// The probe deck holding `actions` as its part's file, framed by `frame`: read, imported in the
/// literal form and built back into the same package, the file byte for byte.
fn builds_back(actions: &[u8], frame: &str) {
    let input = recorded_ink(actions, frame);
    // The deck takes the branch: the content part, related to the ink action file.
    let back = disassemble(&read(&input).unwrap()).unwrap();
    let slide = &back.deck.slides[0];
    let tree = slide
        .slide
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap();
    let part = tree
        .choice
        .iter()
        .find_map(|c| match c {
            p::GroupShapeChoiceChoice::ContentPart(part) => Some(part),
            _ => None,
        })
        .expect("the content part is read");
    let rel = slide
        .rels
        .iter()
        .find(|r| Some(r.id.as_str()) == part.r_id.as_deref())
        .expect("its relationship");
    assert_eq!(rel.kind, INK_ACTION_RELATIONSHIP);
    assert_eq!(rel.target, RelTarget::Asset("ink/inkAction1.xml".into()));
    // The show's ink edits (the eraser, 「슬라이드의 모든 잉크 지우기」) work on InkML parts
    // alone and never name the recording's file.
    assert!(slide_ink_assets(&back.deck, 0).is_empty());
    assert!(slide_inks(&back.deck, 0).is_empty());
    // A show playing the recorded times holds the part back until its stroke starts; the
    // entrance that plays the part is no step and nothing the timeline leaves unplayed.
    let index = tree
        .choice
        .iter()
        .position(|c| matches!(c, p::GroupShapeChoiceChoice::ContentPart(_)))
        .unwrap();
    let ink = RecordedInk::of(&back.deck, 0);
    let first = ink.next_change(0).expect("a stroke starts");
    assert!(ink.waiting(first - 1) > 0);
    let shown = ink
        .held(&back.deck, 0, first - 1, "held")
        .expect("held back");
    assert!(
        !shown.slides[0]
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
            .is_some_and(|t| t.choice.len() == tree.choice.len()),
        "before its first stroke the part is out of the slide"
    );
    assert!(index < tree.choice.len());
    let timeline = SlideTimeline::read(&back.deck, 0).unwrap();
    assert_eq!(timeline.steps(), 1, "no click step");
    assert!(timeline.unplayed().is_empty(), "{:?}", timeline.unplayed());

    // The literal form states the relationship's kind before the file's path.
    let imported = import_pptx(&input).unwrap().files;
    let sources: String = imported
        .iter()
        .filter(|(p, _)| p.ends_with(".tsx"))
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect();
    assert!(
        sources.contains(r#""inkAction:ink/inkAction1.xml""#),
        "{sources}"
    );
    let once = parts(&export_pptx(&imported, ENTRY, None).unwrap_or_else(|e| panic!("{e}")));
    assert_eq!(
        once["ppt/ink/inkAction1.xml"], actions,
        "the file is kept byte for byte"
    );
    let xml = text(&once, "ppt/slides/slide1.xml");
    assert!(
        xml.contains(&format!(
            r#"<mc:Choice xmlns:iact="{IACT}" Requires="p14 iact">"#
        )),
        "the branch declares what it requires: {xml}"
    );
    assert!(xml.contains("<p15:isNarration"), "{xml}");
    assert!(xml.contains(r#"cmd="playFrom(0.0)""#), "{xml}");
    let rels = text(&once, "ppt/slides/_rels/slide1.xml.rels");
    assert!(
        rels.contains(r#"Type="http://schemas.microsoft.com/office/2011/relationships/inkAction" Target="../ink/inkAction1.xml""#),
        "{rels}"
    );
    let id = rels
        .split("<Relationship ")
        .find(|r| r.contains("relationships/inkAction"))
        .and_then(|r| r.split("Id=\"").nth(1))
        .and_then(|r| r.split('"').next())
        .expect("the inkAction relationship");
    assert!(
        xml.contains(&format!(r#"<p:contentPart p14:bwMode="auto" r:id="{id}">"#)),
        "the content part names it: {xml}"
    );
    let types = text(&once, "[Content_Types].xml");
    assert!(
        types.contains(r#"<Override PartName="/ppt/ink/inkAction1.xml" ContentType="application/vnd.ms-office.inkAction+xml"/>"#),
        "{types}"
    );
    // Imported again and built, the package is the same, part for part.
    let bytes = export_pptx(&imported, ENTRY, None).unwrap();
    let again = parts(
        &export_pptx(&import_pptx(&bytes).unwrap().files, ENTRY, None)
            .unwrap_or_else(|e| panic!("{e}")),
    );
    assert_eq!(
        once.keys().collect::<Vec<_>>(),
        again.keys().collect::<Vec<_>>()
    );
    for (name, bytes) in &once {
        assert!(again[name] == *bytes, "{name} differs");
    }
}

/// The slide at `index` of `deck` drawn at half scale: its premultiplied pixels.
fn drawn(deck: &Deck, index: usize) -> Vec<u8> {
    let rendered =
        render_slide(deck, index, &RenderOptions::default()).unwrap_or_else(|e| panic!("{e}"));
    typecore_raster::render(&rendered.list, rendered.faces.as_slice(), 0.5)
        .unwrap_or_else(|e| panic!("{e}"))
        .premultiplied()
        .to_vec()
}

/// How many pixels of `a` and `b` differ by more than antialiasing rounds.
fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(x, y)| x.iter().zip(y.iter()).any(|(p, q)| p.abs_diff(*q) > 2))
        .count()
}

/// Three strokes PowerPoint saved in one part appear each at its own time: before the first
/// none, between the second and the third the first two, drawn where the whole part draws them.
#[test]
fn each_stroke_of_a_part_appears_at_its_own_time_in_its_place() {
    let input = recorded_ink(&fixture("three-strokes.xml"), THREE_STROKES_FRAME);
    let deck = disassemble(&read(&input).unwrap()).unwrap().deck;
    let ink = RecordedInk::of(&deck, 0);
    assert_eq!(
        [0, 2104, 6481, 10930].map(|at| ink.waiting(at)),
        [3, 2, 1, 0]
    );
    assert_eq!(ink.next_change(0), Some(2104));
    assert_eq!(ink.next_change(2104), Some(6481));
    assert_eq!(ink.next_change(6481), Some(10930));
    assert_eq!(ink.next_change(10930), None);
    assert!(ink.held(&deck, 0, 10930, "held").is_none(), "nothing waits");

    let whole = drawn(&deck, 0);
    let none = drawn(&ink.held(&deck, 0, 0, "held").unwrap(), 0);
    let two = ink.held(&deck, 0, 6481, "held").unwrap();
    assert!(
        two.slides[0].key.ends_with("held1"),
        "{}",
        two.slides[0].key
    );
    let two_drawn = drawn(&two, 0);
    assert!(differing(&none, &whole) > 0, "the strokes are drawn");
    assert!(
        differing(&two_drawn, &none) > 0,
        "the first two strokes are drawn"
    );
    assert!(differing(&two_drawn, &whole) > 0, "the third stroke waits");
    // Every pixel the two strokes draw is a pixel of the whole part.
    let stray = two_drawn
        .chunks(4)
        .zip(none.chunks(4))
        .zip(whole.chunks(4))
        .filter(|((two, none), whole)| {
            let moved = |a: &[u8], b: &[u8]| a.iter().zip(b).any(|(p, q)| p.abs_diff(*q) > 2);
            moved(two, none) && moved(two, whole)
        })
        .count();
    assert_eq!(stray, 0, "the strokes stay in their places");
}
