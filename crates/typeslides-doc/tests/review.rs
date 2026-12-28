//! The review diagnostics over built decks (`docs/design/agent-authoring.md`, visual review
//! diagnostics, layout report), and the map from each shape-tree element to where it was
//! written that they place their records with.

use crate::common;
use crate::common::plan_deck::written as deck;

use std::collections::BTreeSet;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;
use typecore_font::{AppFonts, extracted_face};
use typeslides_doc::ElementRef;
use typeslides_doc::{
    CONFIG, Code, DeckModel, Diagnostic, ENTRY, Inventory, InventoryCache, LayoutKind, LowContrast,
    LowWords, Measured, PLAN, RenderReason, ReviewMemo, Severity, SlideRecord, build, deck_config,
    import_pptx, layout_groups, layout_placed, read_folder, review, review_of, slide_records,
    slide_records_of,
};
use typeslides_model::schema::p;
use typeslides_registry::kinds::SLIDE;

fn folder(relative: &str) -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)).unwrap()
}

fn built(relative: &str) -> Built {
    build(&folder(relative), ENTRY, None).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

/// Every element of a shape tree by location, with its kind's name.
fn entries(tree: &p::GroupShape, at: &[usize], out: &mut Vec<(Vec<usize>, &'static str)>) {
    for (i, entry) in tree.choice.iter().enumerate() {
        let mut here = at.to_vec();
        here.push(i);
        let kind = match entry {
            p::GroupShapeChoiceChoice::Sp(_) => "sp",
            p::GroupShapeChoiceChoice::GrpSp(g) => {
                entries(g, &here, out);
                "grpSp"
            }
            p::GroupShapeChoiceChoice::GraphicFrame(_) => "graphicFrame",
            p::GroupShapeChoiceChoice::CxnSp(_) => "cxnSp",
            p::GroupShapeChoiceChoice::Pic(_) => "pic",
            _ => "other",
        };
        out.push((here, kind));
    }
}

/// The kind of element a component writes, `None` for one whose element is whichever
/// branch of alternate content was read.
fn kind_of(component: &str) -> Option<&'static str> {
    match component {
        "Shape" | "TextBox" => Some("sp"),
        "Picture" => Some("pic"),
        "GraphicFrame" | "Chart" | "ExtendedChart" | "SmartArt" | "Diagram" | "OleObject" => {
            Some("graphicFrame")
        }
        "Connector" => Some("cxnSp"),
        "Group" | "GroupShape" => Some("grpSp"),
        _ => None,
    }
}

fn sites_match_the_shape_trees(relative: &str) {
    sites_match(&built(relative), relative);
}

fn sites_match(built: &Built, relative: &str) {
    let deck_model = DeckModel::of(built);
    for slide in &deck_model.deck.slides {
        let tree = slide
            .slide
            .c_sld
            .as_deref()
            .unwrap()
            .sp_tree
            .as_deref()
            .unwrap();
        let mut found = Vec::new();
        entries(tree, &[], &mut found);
        let sites: Vec<_> = built
            .sites
            .shapes()
            .filter(|site| site.of(SLIDE, &slide.key))
            .collect();
        let at: BTreeSet<&Vec<usize>> = sites.iter().map(|site| &site.location).collect();
        let want: BTreeSet<&Vec<usize>> = found.iter().map(|(l, _)| l).collect();
        assert_eq!(at, want, "{relative} slide {}", slide.key);
        for site in sites {
            let kind = found.iter().find(|(l, _)| *l == site.location).unwrap().1;
            if let Some(expected) = kind_of(&site.component) {
                assert_eq!(
                    kind, expected,
                    "{relative} slide {} {:?}: {}",
                    slide.key, site.location, site.component
                );
            }
        }
    }
}

#[test]
fn every_slide_element_has_the_site_it_was_written_at() {
    for deck in [
        "../../testing/decks/quarterly",
        "../../testing/decks/deck-files",
        "../../testing/feature-deck/deck",
    ] {
        sites_match_the_shape_trees(deck);
    }
}

/// The feature deck's review findings are each fixed in the deck or kept by its config
/// with a reason, and every reason the config gives still keeps a finding.
#[test]
fn the_feature_decks_review_findings_are_fixed_or_kept() {
    let fonts = common::app_fonts();
    let files = folder("../../testing/feature-deck/deck");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let found = review(&built, &files, Some(&fonts));
    let config = deck_config(&files).unwrap();
    // The families the app font set lacks are named, and no substitute breaks a text
    // elsewhere: Carlito and Liberation Sans set the deck's Calibri and Arial text as the
    // families' rows do, once neither side kerns.
    let errors: Vec<&Diagnostic> = found
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert_eq!(errors, Vec::<&Diagnostic>::new());
    let open: Vec<&Diagnostic> = found
        .iter()
        .filter(|d| d.code != Code::FontSubstituted)
        .filter(|d| !config.review.kept.iter().any(|k| k.keeps(d)))
        .collect();
    assert_eq!(open, Vec::<&Diagnostic>::new());
    for kept in &config.review.kept {
        assert!(
            found.iter().any(|d| kept.keeps(d)),
            "{kept:?} keeps no finding"
        );
    }
    assert!(
        found
            .iter()
            .filter(|d| d.code != Code::FontSubstituted)
            .all(|d| d.severity == Severity::Info && d.message.contains("(kept: ")),
        "a kept finding is information with its reason"
    );
}

/// The layout report of the feature deck gives the reason to every element at which a finding
/// its config keeps was found, measured with the app font set.
#[test]
fn the_feature_decks_kept_findings_are_rendered_with_the_kept_warning() {
    let fonts = common::app_fonts();
    let files = folder("../../testing/feature-deck/deck");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let config = deck_config(&files).unwrap();
    let path_of = |element: Option<&ElementRef>| {
        element
            .map(|e| e.path.to_string())
            .filter(|p| !p.is_empty())
    };
    let kept: BTreeSet<String> = review(&built, &files, Some(&fonts))
        .iter()
        .filter(|d| config.review.kept.iter().any(|k| k.keeps(d)))
        .filter_map(|d| path_of(d.element.as_ref()))
        .collect();
    let marked: BTreeSet<String> = slide_records(&built, &files, Some(&fonts))
        .iter()
        .flat_map(|s| &s.elements)
        .filter(|e| e.render_reasons.contains(&RenderReason::KeptWarning))
        .filter_map(|e| path_of(e.site.as_ref().and_then(|s| s.site.element.as_ref())))
        .collect();
    assert!(!kept.is_empty());
    assert_eq!(
        kept.difference(&marked).collect::<Vec<_>>(),
        Vec::<&String>::new()
    );
}

#[test]
fn a_transition_before_a_laid_out_element_leaves_its_frame_on_that_element() {
    // The alternate content fills the slide's transition and stands in no shape tree, so the
    // Box's shape is the slide's first element.
    let mut files = folder("../../testing/decks/quarterly");
    let plan = "slides/plan.tsx";
    let module = r#"// typecore: imported
import { Box, Shape, Slide } from "@typeslides/components";
import { AlternateContent, Choice, Fallback } from "@typeslides/components/preserved";

export default function Plan() {
  return (
    <Slide layout="title-content" key="plan">
      <AlternateContent>
        <Choice requires="p14" transition={{ flash: true, spd: "med" }} />
        <Fallback transition={{ fade: true, spd: "med" }} />
      </AlternateContent>
      <Box padding="1cm">
        <Shape key="boxed" geometry="rect" height="2cm" />
      </Box>
    </Slide>
  );
}
"#;
    files.insert(plan.into(), module.as_bytes().to_vec());
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let index = DeckModel::of(&built)
        .deck
        .slides
        .iter()
        .position(|s| s.key == "plan")
        .unwrap();
    let deck_model = DeckModel::of(&built);
    let tree = deck_model.deck.slides[index]
        .slide
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap();
    let p::GroupShapeChoiceChoice::Sp(shape) = &tree.choice[0] else {
        panic!("the first element is the Box's shape");
    };
    let xfrm = shape
        .sp_pr
        .as_deref()
        .unwrap()
        .xfrm
        .as_deref()
        .expect("a laid-out frame");
    let off = xfrm.off.as_deref().unwrap();
    assert_eq!(
        (off.x.map(|x| x.0), off.y.map(|y| y.0)),
        (Some(360_000), Some(360_000))
    );
    sites_match(&built, "plan with a transition");
}

pub(crate) fn reviewed(files: &Files) -> Vec<Diagnostic> {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    review(&built, files, None)
}

pub(crate) fn of(found: &[Diagnostic], code: Code) -> Vec<&Diagnostic> {
    found.iter().filter(|d| d.code == code).collect()
}

/// The line of `deck.tsx` holding `text`.
fn line_of(files: &Files, text: &str) -> u32 {
    let source = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    let index = source
        .lines()
        .position(|l| l.contains(text))
        .unwrap_or_else(|| panic!("{text}"));
    u32::try_from(index + 1).unwrap()
}

pub(crate) fn at(d: &Diagnostic, files: &Files, text: &str) {
    let source = d
        .source
        .as_ref()
        .unwrap_or_else(|| panic!("no source: {d:#?}"));
    assert_eq!(source.file, "deck.tsx", "{d:#?}");
    assert_eq!(source.line, line_of(files, text), "{d:#?}");
}

const BOX: &str = "geometry=\"rect\"";

#[test]
fn text_past_its_box_is_layout_overflow_measured_by_estimate() {
    let files = deck(
        r#"    <Slide layout="title-content" key="a">
      <TextBox key="long" frame={{ x: "2cm", y: "2cm", width: "4cm", height: "1cm" }}>
        <P><R>one two three four five six seven eight nine ten eleven twelve</R></P>
      </TextBox>
      <TextBox key="short" frame={{ x: "2cm", y: "5cm", width: "10cm", height: "3cm" }}>
        <P><R>fits</R></P>
      </TextBox>
    </Slide>"#,
        "{}",
    );
    let found = reviewed(&files);
    let over = of(&found, Code::LayoutOverflow);
    assert_eq!(over.len(), 1, "{over:#?}");
    assert_eq!(over[0].severity, Severity::Warning);
    assert_eq!(over[0].measured, Some(Measured::Estimate));
    assert!(
        over[0]
            .expected_range
            .as_ref()
            .and_then(|r| r.max)
            .is_some()
    );
    // How far it runs past is stated in EMU beside the sentence that writes it in centimetres.
    let past = over[0].overflow.expect("how far the text runs past");
    let cm = (past as f64 / 3600.0).round_ties_even() / 100.0;
    assert!(
        past > 0 && over[0].message.contains(&format!("runs {cm}cm past")),
        "{past}: {}",
        over[0].message
    );
    at(over[0], &files, "key=\"long\"");
}

#[test]
fn a_finding_the_config_keeps_is_information_with_its_reason() {
    let slides = r#"    <Slide layout="title-content" key="a">
      <TextBox key="long" frame={{ x: "2cm", y: "2cm", width: "4cm", height: "1cm" }}>
        <P><R>one two three four five six seven eight nine ten eleven twelve</R></P>
      </TextBox>
    </Slide>"#;
    let keep = |file: &str| {
        format!(
            r#"{{ "review": {{ "kept": [ {{ "code": "layout-overflow", "file": "{file}", "reason": "the source deck's box" }} ] }} }}"#
        )
    };
    let found = reviewed(&deck(slides, &keep("deck.tsx")));
    let over = of(&found, Code::LayoutOverflow);
    assert_eq!(over.len(), 1, "{over:#?}");
    assert_eq!(over[0].severity, Severity::Info);
    assert!(
        over[0].message.ends_with("(kept: the source deck's box)"),
        "{}",
        over[0].message
    );
    // An entry for another module keeps nothing here.
    let found = reviewed(&deck(slides, &keep("slides/plan.tsx")));
    assert_eq!(
        of(&found, Code::LayoutOverflow)[0].severity,
        Severity::Warning
    );
}

#[test]
fn an_element_past_the_slide_is_an_error_with_text_and_a_warning_without() {
    let files = deck(
        &format!(
            r#"    <Slide layout="title-content" key="a">
      <TextBox key="words" frame={{{{ x: "-1cm", y: "2cm", width: "4cm", height: "2cm" }}}}><P><R>words</R></P></TextBox>
      <Shape key="bar" {BOX} frame={{{{ x: "30cm", y: "2cm", width: "5cm", height: "1cm" }}}} />
      <Shape key="inside" {BOX} frame={{{{ x: "3cm", y: "8cm", width: "5cm", height: "1cm" }}}} />
    </Slide>"#
        ),
        "{}",
    );
    let found = reviewed(&files);
    let off = of(&found, Code::LayoutOffSlide);
    assert_eq!(off.len(), 2, "{off:#?}");
    assert_eq!(off[0].severity, Severity::Error);
    at(off[0], &files, "key=\"words\"");
    assert!(off[0].message.contains("left by 1cm"), "{}", off[0].message);
    assert_eq!(off[1].severity, Severity::Warning);
    at(off[1], &files, "key=\"bar\"");
}

#[test]
fn overlapping_elements_are_reported_only_under_the_policys_overlap() {
    let slides = format!(
        r#"    <Slide layout="title-content" key="a">
      <TextBox key="one" frame={{{{ x: "2cm", y: "2cm", width: "6cm", height: "2cm" }}}}><P><R>first</R></P></TextBox>
      <TextBox key="two" frame={{{{ x: "4cm", y: "3cm", width: "6cm", height: "2cm" }}}}><P><R>second</R></P></TextBox>
      <Shape key="card" {BOX} frame={{{{ x: "12cm", y: "2cm", width: "6cm", height: "6cm" }}}} />
      <TextBox key="on-card" frame={{{{ x: "13cm", y: "3cm", width: "4cm", height: "2cm" }}}}><P><R>covered</R></P></TextBox>
      <Shape key="half" {BOX} frame={{{{ x: "20cm", y: "2cm", width: "4cm", height: "2cm" }}}} />
      <TextBox key="over-half" frame={{{{ x: "22cm", y: "3cm", width: "4cm", height: "2cm" }}}}><P><R>partly</R></P></TextBox>
    </Slide>"#
    );
    assert!(of(&reviewed(&deck(&slides, "{}")), Code::LayoutOverlap).is_empty());
    let files = deck(&slides, r#"{ "policy": { "overlap": "0.1cm" } }"#);
    let found = reviewed(&files);
    let overlaps = of(&found, Code::LayoutOverlap);
    // The text box on the card covers no decoration whole: the card is larger. It is still
    // reported, as the half-covered rectangle is; the two text boxes are an error.
    let lines: Vec<(Severity, u32)> = overlaps
        .iter()
        .map(|d| (d.severity, d.source.as_ref().unwrap().line))
        .collect();
    assert_eq!(
        lines,
        [
            (Severity::Error, line_of(&files, "key=\"one\"")),
            (Severity::Warning, line_of(&files, "key=\"card\"")),
            (Severity::Warning, line_of(&files, "key=\"half\"")),
        ]
    );
}

#[test]
fn a_family_measured_in_another_face_is_font_substituted() {
    let fonts = common::app_fonts();
    let files = folder("../../testing/decks/quarterly");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let found = review(&built, &files, Some(&fonts));
    let substituted = of(&found, Code::FontSubstituted);
    assert!(
        substituted
            .iter()
            .any(|d| d.actual.as_deref() == Some("Calibri")),
        "{substituted:#?}"
    );
    assert!(substituted.iter().all(|d| d.severity == Severity::Warning));
}

/// A slide naming `family` for a sentence in a narrow box, so a face of other widths breaks
/// it elsewhere.
fn narrow_text_in(family: &str) -> Files {
    deck(
        &format!(
            r#"    <Slide layout="title-content" key="a">
      <TextBox key="named" frame={{{{ x: "2cm", y: "2cm", width: "6cm", height: "12cm" }}}}>
        <P><R font={{{{ latin: "{family}" }}}} size="18pt">The quick brown fox jumps over the lazy dog while the band plays on and on</R></P>
      </TextBox>
    </Slide>"#
        ),
        "{}",
    )
}

#[test]
fn a_substitute_that_breaks_lines_unlike_the_named_faces_metrics_is_an_error() {
    let fonts = common::app_fonts();
    // Century Gothic is in the extracted table and absent from the app font set, whose
    // substitute sets Latin text narrower.
    let files = narrow_text_in("Century Gothic");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let found = review(&built, &files, Some(&fonts));
    let substituted = of(&found, Code::FontSubstituted);
    let errors: Vec<_> = substituted
        .iter()
        .filter(|d| d.actual.as_deref() == Some("Century Gothic"))
        .collect();
    assert_eq!(errors.len(), 1, "{substituted:#?}");
    assert_eq!(errors[0].severity, Severity::Error);
    assert_eq!(errors[0].measured, Some(Measured::Faces));
    at(errors[0], &files, "key=\"named\"");
    // A family the table holds no row for stays a warning for the deck.
    let files = narrow_text_in("Nonesuch Display");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let found = review(&built, &files, Some(&fonts));
    let substituted = of(&found, Code::FontSubstituted);
    let missing: Vec<_> = substituted
        .iter()
        .filter(|d| d.actual.as_deref() == Some("Nonesuch Display"))
        .collect();
    assert_eq!(missing.len(), 1, "{substituted:#?}");
    assert_eq!(missing[0].severity, Severity::Warning);
    assert!(missing[0].source.is_none(), "{:#?}", missing[0]);
}

/// The review and the slide records of `built` read through `cache`, and read afresh.
fn cached_and_fresh(
    built: &Built,
    files: &Files,
    fonts: &Arc<AppFonts>,
    cache: &mut InventoryCache,
) {
    let cached = Inventory::read_cached(
        built,
        files,
        Some(fonts),
        &mut DocumentFaces::default(),
        cache,
    );
    let fresh = Inventory::read(built, files, Some(fonts));
    assert_eq!(review_of(&cached), review_of(&fresh));
    assert_eq!(slide_records_of(&cached), slide_records_of(&fresh));
}

#[test]
fn a_slide_read_before_is_taken_from_the_inventory_cache_as_it_would_be_measured() {
    let fonts = common::app_fonts();
    let mut files = folder("../../testing/decks/quarterly");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let deck_model = DeckModel::of(&built);
    let slides = deck_model.deck.slides.len() as u64;
    let mut cache = InventoryCache::default();
    cached_and_fresh(&built, &files, &fonts, &mut cache);
    assert_eq!(cache.measured(), slides);
    cached_and_fresh(&built, &files, &fonts, &mut cache);
    assert_eq!(cache.measured(), slides, "every slide taken from the cache");
    // One slide's text: that slide alone is measured again.
    let plan = "slides/plan.tsx";
    let text = String::from_utf8(files[plan].clone()).unwrap();
    files.insert(
        plan.into(),
        text.replacen("다음 분기 계획", "다음 계획", 1).into_bytes(),
    );
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    cached_and_fresh(&built, &files, &fonts, &mut cache);
    assert_eq!(cache.measured(), slides + 1);
    // A layout's placeholder: every slide reads the masters, so every slide is measured.
    let master = "masters/corporate.tsx";
    let text = String::from_utf8(files[master].clone()).unwrap();
    files.insert(
        master.into(),
        text.replacen("height: \"12.6cm\"", "height: \"6cm\"", 1)
            .into_bytes(),
    );
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    cached_and_fresh(&built, &files, &fonts, &mut cache);
    assert_eq!(cache.measured(), 2 * slides + 1);
}

/// Two slides, each holding the same banner at `banner_x` and a text of its own.
fn bannered(banner_x: &str, first: &str) -> Files {
    bannered_pages(banner_x, &[first, "Words of the second page"])
}

/// A slide for each of `pages`, each holding the same banner at `banner_x` and that text.
fn bannered_pages(banner_x: &str, pages: &[&str]) -> Files {
    let slide = |key: &str, words: &str| {
        format!(
            r#"    <Slide layout="title-content" key="{key}">
      <TextBox key="banner" frame={{{{ x: "{banner_x}", y: "1cm", width: "12cm", height: "2cm" }}}}>
        <P>Every page carries this banner</P>
      </TextBox>
      <TextBox key="t" frame={{{{ x: "2cm", y: "4cm", width: "12cm", height: "4cm" }}}}>
        <P>{words}</P>
      </TextBox>
    </Slide>"#
        )
    };
    let slides: Vec<String> = pages
        .iter()
        .enumerate()
        .map(|(i, words)| slide(&format!("s{i}"), words))
        .collect();
    deck(&slides.join("\n"), "{}")
}

#[test]
fn a_reading_of_some_slides_takes_kept_measurements_and_keeps_the_others() {
    let fonts = common::app_fonts();
    let files = bannered_pages("2cm", &["First words", "Second words", "Third words"]);
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let mut whole = InventoryCache::default();
    whole.read_stored("typeslides test", Vec::new());
    Inventory::read_cached(
        &built,
        &files,
        Some(&fonts),
        &mut DocumentFaces::default(),
        &mut whole,
    );
    let kept = whole.stored_bytes().unwrap();
    let mut some = InventoryCache::default();
    some.read_stored("typeslides test", kept.clone());
    let only = BTreeSet::from([1]);
    let read = Inventory::read_slides_kept(
        &built,
        &files,
        Some(&fonts),
        &mut DocumentFaces::default(),
        &mut some,
        &only,
    );
    let fresh = Inventory::read_slides(
        &built,
        &files,
        Some(&fonts),
        &mut DocumentFaces::default(),
        &only,
    );
    assert_eq!(slide_records_of(&read), slide_records_of(&fresh));
    assert_eq!(
        some.texts_measured(),
        0,
        "the slide's texts taken from the file"
    );
    assert_eq!(
        some.stored_bytes(),
        Some(kept),
        "the other slides' texts kept"
    );
}

#[test]
fn a_reading_of_some_slides_measures_a_text_past_its_box_as_a_whole_reading_does() {
    let fonts = common::app_fonts();
    let long = "Words that go on past the box. ".repeat(40);
    let files = bannered_pages("2cm", &["First words", &long]);
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let mut folder = DocumentFaces::default();
    let fresh = Inventory::read(&built, &files, Some(&fonts));
    let whole = slide_records_of(&fresh);
    let fits = |r: &SlideRecord| {
        let texts = r.elements.iter().filter_map(|e| e.text.as_ref());
        texts.filter_map(|t| t.fitting_size).count()
    };
    assert_eq!(fits(&whole[1]), 1, "the text goes past its box");

    let mut cache = InventoryCache::default();
    let only = BTreeSet::from([1]);
    let read =
        Inventory::read_slides_kept(&built, &files, Some(&fonts), &mut folder, &mut cache, &only);
    assert_eq!(slide_records_of(&read), whole[1..]);
    // The texts it kept are the ones a later reading of every slide takes.
    let later = Inventory::read_cached(&built, &files, Some(&fonts), &mut folder, &mut cache);
    assert_eq!(slide_records_of(&later), whole);
}

#[test]
fn a_slide_added_or_removed_keeps_every_text_measured() {
    let fonts = common::app_fonts();
    let two = ["Words of the first page", "Words of the second page"];
    let three = [two[0], two[1], "Words of the third page"];
    let mut cache = InventoryCache::default();
    cache.read_stored("typeslides test", Vec::new());
    let read = |pages: &[&str], cache: &mut InventoryCache| {
        let files = bannered_pages("2cm", pages);
        let built = build(&files, ENTRY, Some(&fonts)).unwrap();
        cached_and_fresh(&built, &files, &fonts, cache);
    };
    read(&two, &mut cache);
    assert_eq!(cache.texts_measured(), 3);
    let kept = cache.stored_bytes().unwrap();
    read(&three, &mut cache);
    assert_eq!(cache.texts_measured(), 4, "the third page's words alone");
    read(&two, &mut cache);
    assert_eq!(
        cache.texts_measured(),
        4,
        "a slide removed measures nothing"
    );
    assert_eq!(cache.texts_held(), 3, "the removed slide's text let go");
    // A file kept before a slide was added still serves the slides it measured.
    let mut next = InventoryCache::default();
    next.read_stored("typeslides test", kept);
    read(&three, &mut next);
    assert_eq!(next.texts_measured(), 1);
}

#[test]
fn an_edit_read_slide_by_slide_keeps_only_the_texts_of_the_deck_as_it_stands() {
    let fonts = common::app_fonts();
    let mut cache = InventoryCache::default();
    let mut memo = ReviewMemo::default();
    for (round, words) in ["first", "second", "third", "fourth"].iter().enumerate() {
        let files = bannered("2cm", &format!("The {words} words of the first page"));
        let built = build(&files, ENTRY, Some(&fonts)).unwrap();
        let found: Vec<Diagnostic> = memo
            .review(
                &built,
                &files,
                Some(&fonts),
                &mut DocumentFaces::default(),
                &mut cache,
            )
            .into_iter()
            .map(Arc::unwrap_or_clone)
            .collect();
        assert_eq!(found, review(&built, &files, Some(&fonts)));
        assert_eq!(cache.texts_measured(), 3 + round as u64);
        assert_eq!(cache.texts_held(), 3, "round {round}");
    }
}

#[test]
fn an_edit_every_slide_holds_measures_only_the_texts_it_changed() {
    let fonts = common::app_fonts();
    let mut cache = InventoryCache::default();
    let read = |files: &Files, cache: &mut InventoryCache| {
        let built = build(files, ENTRY, Some(&fonts)).unwrap();
        cached_and_fresh(&built, files, &fonts, cache);
    };
    read(&bannered("2cm", "Words of the first page"), &mut cache);
    assert_eq!(cache.measured(), 2);
    // The banner is one text measured once, whatever slides hold it.
    let texts = cache.texts_measured();
    assert_eq!(texts, 3, "the banner and the two pages' texts");
    // The banner moves on every slide: both slides are read again, and no text is measured.
    read(&bannered("3cm", "Words of the first page"), &mut cache);
    assert_eq!(cache.measured(), 4);
    assert_eq!(
        cache.texts_measured(),
        texts,
        "every text taken from the cache"
    );
    // One page's words: that text alone is measured.
    read(
        &bannered("3cm", "Other words of the first page"),
        &mut cache,
    );
    assert_eq!(cache.texts_measured(), texts + 1);
}

#[test]
fn measurements_kept_by_one_run_are_taken_by_the_next_only_when_whole_and_alike() {
    let fonts = common::app_fonts();
    let files = bannered("2cm", "Words of the first page");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let run = |identity: &str, bytes: Vec<u8>| {
        let mut cache = InventoryCache::default();
        cache.read_stored(identity, bytes);
        cached_and_fresh(&built, &files, &fonts, &mut cache);
        cache
    };
    let first = run("typeslides test", Vec::new());
    assert_eq!(first.texts_measured(), 3);
    let kept = first.stored_bytes().expect("the measurements as a file");
    // The next run measures nothing, and reads as a fresh one.
    let next = run("typeslides test", kept.clone());
    assert_eq!(next.texts_measured(), 0, "every text taken from the file");
    assert_eq!(next.stored_bytes().as_ref(), Some(&kept));
    // Another program, or a file cut short or changed, is measured anew.
    assert_eq!(run("typeslides other", kept.clone()).texts_measured(), 3);
    assert_eq!(
        run("typeslides test", kept[..kept.len() / 2].to_vec()).texts_measured(),
        3
    );
    let mut changed = kept.clone();
    let at = changed.len() - 40;
    changed[at] = if changed[at] == b'1' { b'2' } else { b'1' };
    assert_eq!(run("typeslides test", changed).texts_measured(), 3);
    // Other fonts measure otherwise: the file is left unread.
    let other = run("typeslides test", kept);
    assert_eq!(other.texts_measured(), 0);
    let mut cache = InventoryCache::default();
    cache.read_stored("typeslides test", other.stored_bytes().unwrap());
    Inventory::read_cached(
        &built,
        &files,
        None,
        &mut DocumentFaces::default(),
        &mut cache,
    );
    assert_eq!(cache.texts_measured(), 3, "measured by estimate");
}

/// Two slides, each a text in its own frame set in `first` and `second`.
fn two_framed_texts(first: &str, second: &str) -> Files {
    let slide = |key: &str, family: &str| {
        format!(
            r#"    <Slide layout="title-content" key="{key}">
      <TextBox key="t" frame={{{{ x: "2cm", y: "2cm", width: "12cm", height: "4cm" }}}}>
        <P><R font={{{{ latin: "{family}" }}}} size="18pt">Framed text</R></P>
      </TextBox>
    </Slide>"#
        )
    };
    deck(
        &format!("{}\n{}", slide("a", first), slide("b", second)),
        "{}",
    )
}

#[test]
fn a_family_a_cached_slide_named_is_still_substituted_when_the_slide_that_asked_first_drops_it() {
    let fonts = common::app_fonts();
    let named = |files: &Files, cache: &mut InventoryCache| -> bool {
        let built = build(files, ENTRY, Some(&fonts)).unwrap();
        // The layout measures no element placed by its own frame, so the family is the
        // inventory's to report.
        assert!(
            !DeckModel::of(&built)
                .layout
                .substitutions
                .iter()
                .any(|s| s.requested == "Nonesuch Display")
        );
        let found = review_of(&Inventory::read_cached(
            &built,
            files,
            Some(&fonts),
            &mut DocumentFaces::default(),
            cache,
        ));
        of(&found, Code::FontSubstituted)
            .iter()
            .any(|d| d.actual.as_deref() == Some("Nonesuch Display"))
    };
    let mut cache = InventoryCache::default();
    assert!(named(
        &two_framed_texts("Nonesuch Display", "Nonesuch Display"),
        &mut cache
    ));
    // Slide a, which asked for the family first, drops it; slide b comes from the cache.
    assert!(named(
        &two_framed_texts("Carlito", "Nonesuch Display"),
        &mut cache
    ));
    assert_eq!(cache.measured(), 3);
}

#[test]
fn a_familys_row_measures_only_the_texts_of_the_slides_that_asked_for_it() {
    let fonts = common::app_fonts();
    // Century Gothic is in the extracted table and absent from the app font set.
    let files = two_framed_texts("Century Gothic", "Carlito");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let mut cache = InventoryCache::default();
    let inventory = Inventory::read_cached(
        &built,
        &files,
        Some(&fonts),
        &mut DocumentFaces::default(),
        &mut cache,
    );
    let records = slide_records_of(&inventory);
    let texts = |key: &str| {
        records
            .iter()
            .find(|r| r.key == key)
            .unwrap()
            .elements
            .iter()
            .filter(|e| e.text.is_some())
            .count() as u64
    };
    let substituted: Vec<_> = of(&review_of(&inventory), Code::FontSubstituted)
        .into_iter()
        .filter_map(|d| d.actual.clone())
        .collect();
    assert!(
        substituted.iter().any(|f| f == "Century Gothic"),
        "{substituted:?}"
    );
    // Century Gothic is the one substituted family with a row, and slide b never asks for
    // it: only slide a's texts are measured by the row.
    let families: BTreeSet<&String> = substituted
        .iter()
        .filter(|f| extracted_face(f, 400, false).is_some())
        .collect();
    assert_eq!(families.len(), 1, "{families:?}");
    assert_eq!(texts("b"), 1);
    assert_eq!(cache.row_measured(), texts("a"));
}

#[test]
fn a_reading_for_fitting_measures_no_text_by_a_familys_row_and_keeps_the_texts_lines() {
    let fonts = common::app_fonts();
    // Century Gothic is in the extracted table and absent from the app font set.
    let files = two_framed_texts("Century Gothic", "Carlito");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let only: BTreeSet<usize> = (0..DeckModel::of(&built).deck.slides.len()).collect();
    let mut fitting = InventoryCache::default();
    let fitted = Inventory::read_slides_cached(
        &built,
        &files,
        Some(&fonts),
        &mut DocumentFaces::default(),
        &mut fitting,
        &only,
    );
    assert_eq!(fitting.row_measured(), 0);
    let mut cache = InventoryCache::default();
    let reviewed = Inventory::read_cached(
        &built,
        &files,
        Some(&fonts),
        &mut DocumentFaces::default(),
        &mut cache,
    );
    assert!(cache.row_measured() > 0);
    let lines = |inventory: &Inventory<'_>| {
        slide_records_of(inventory)
            .iter()
            .flat_map(|r| r.elements.iter().map(|e| e.text.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(&fitted), lines(&reviewed));
}

#[test]
fn a_reading_for_fitting_gives_each_paragraphs_lines_and_searches_no_fitting_size() {
    let fonts = common::app_fonts();
    let paragraph = |words: usize| {
        format!(
            "<P><R size=\"18pt\">{}</R></P>",
            "넘치는 문장 ".repeat(words)
        )
    };
    let alone = |body: &str, key: &str| {
        format!(
            r#"    <Slide layout="title-content" key="{key}">
      <TextBox key="t" frame={{{{ x: "2cm", y: "2cm", width: "12cm", height: "3cm" }}}}>
        {body}
      </TextBox>
    </Slide>"#
        )
    };
    let words = [3, 40, 12, 25];
    let mut slides = vec![alone(
        &words.iter().map(|&w| paragraph(w)).collect::<String>(),
        "all",
    )];
    slides.extend(
        words
            .iter()
            .enumerate()
            .map(|(i, &w)| alone(&paragraph(w), &format!("p{i}"))),
    );
    let files = deck(&slides.join("\n"), "{}");
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let only: BTreeSet<usize> = (0..DeckModel::of(&built).deck.slides.len()).collect();
    let fitted = Inventory::read_slides_cached(
        &built,
        &files,
        Some(&fonts),
        &mut DocumentFaces::default(),
        &mut InventoryCache::default(),
        &only,
    );
    let records = slide_records_of(&fitted);
    let text = |key: &str| {
        records
            .iter()
            .find(|r| r.key == key)
            .and_then(|r| r.elements.iter().find_map(|e| e.text.clone()))
            .expect("a text")
    };
    let all = text("all");
    assert!(all.lines > all.capacity, "{all:?}");
    assert_eq!(all.fitting_size, None);
    let alone: Vec<usize> = (0..words.len())
        .map(|i| text(&format!("p{i}")).lines)
        .collect();
    assert_eq!(all.paragraph_lines, alone);
    assert_eq!(all.paragraph_lines.iter().sum::<usize>(), all.lines);
    let reviewed = Inventory::read(&built, &files, Some(&fonts));
    let records = slide_records_of(&reviewed);
    let found = records
        .iter()
        .find(|r| r.key == "all")
        .and_then(|r| r.elements.iter().find_map(|e| e.text.clone()))
        .expect("a text");
    assert!(found.fitting_size.is_some());
}

#[test]
fn an_element_marked_as_background_overlaps_nothing() {
    let decorative = r#"nvSpPr={{ cNvPr: { extLst: { ext: [{ uri: "{C183D7F6-B498-43B3-948B-1728B52AA6E4}", decorative: { val: true } }] } } }}"#;
    let slide = |marker: &str| {
        format!(
            r#"    <Slide layout="title-content" key="a">
      <Shape key="band" {BOX} {marker} frame={{{{ x: "2cm", y: "2cm", width: "6cm", height: "2cm" }}}} />
      <TextBox key="over" frame={{{{ x: "4cm", y: "3cm", width: "6cm", height: "2cm" }}}}><P><R>over</R></P></TextBox>
    </Slide>"#
        )
    };
    let policy = r#"{ "policy": { "overlap": "0.1cm" } }"#;
    let found = reviewed(&deck(&slide(""), policy));
    assert_eq!(of(&found, Code::LayoutOverlap).len(), 1, "{found:#?}");
    let found = reviewed(&deck(&slide(decorative), policy));
    assert_eq!(of(&found, Code::LayoutOverlap), Vec::<&Diagnostic>::new());
    // The excused pair is kept: both elements are rendered with the reason.
    let kept = |marker: &str| {
        let files = deck(&slide(marker), policy);
        let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
        slide_records(&built, &files, None)[0]
            .elements
            .iter()
            .filter(|e| e.render_reasons.contains(&RenderReason::KeptWarning))
            .count()
    };
    assert_eq!(kept(""), 0);
    assert_eq!(kept(decorative), 2);
}

/// The render reasons of the element keyed `key` on the first of `slides`.
fn reasons_in(slides: &[SlideRecord], key: &str) -> Vec<RenderReason> {
    slides[0]
        .elements
        .iter()
        .find(|e| {
            e.site
                .as_ref()
                .and_then(|s| s.site.element.as_ref())
                .and_then(|e| e.key.as_deref())
                == Some(key)
        })
        .unwrap_or_else(|| panic!("{key}"))
        .render_reasons
        .clone()
}

/// The render reasons of the element keyed `key` on the first slide of `files`' report,
/// measured by estimate.
pub(crate) fn reasons_of(files: &Files, key: &str) -> Vec<RenderReason> {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    reasons_in(&slide_records(&built, files, None), key)
}

pub(crate) fn keeping(code: &str, file: &str, extra_policy: &str) -> String {
    format!(
        r#"{{ {extra_policy} "review": {{ "kept": [ {{ "code": "{code}", "file": "{file}", "reason": "drawn as the source deck draws it" }} ] }} }}"#
    )
}

#[test]
fn an_element_a_kept_finding_was_found_at_is_rendered_with_the_kept_warning() {
    let slides = format!(
        r#"    <Slide layout="title-content" key="a">
      <TextBox key="long" frame={{{{ x: "2cm", y: "2cm", width: "4cm", height: "1cm" }}}}>
        <P><R>one two three four five six seven eight nine ten eleven twelve</R></P>
      </TextBox>
      <Shape key="bar" {BOX} frame={{{{ x: "30cm", y: "5cm", width: "5cm", height: "1cm" }}}} />
      <Shape key="inside" {BOX} frame={{{{ x: "3cm", y: "8cm", width: "5cm", height: "1cm" }}}} />
    </Slide>"#
    );
    let reasons = |config: &str| {
        let files = deck(&slides, config);
        ["long", "bar", "inside"].map(|key| reasons_of(&files, key))
    };
    let kept = [RenderReason::KeptWarning];
    // Nothing is kept: the two findings stand and no element carries the reason.
    assert_eq!(reasons("{}"), [vec![], vec![], vec![]]);
    // The off-slide finding is kept: its element carries the reason, the overflowing text,
    // whose finding is not kept, and the element with no finding do not.
    let config = keeping("layout-off-slide", "deck.tsx", "");
    let files = deck(&slides, &config);
    let found = reviewed(&files);
    assert_eq!(of(&found, Code::LayoutOffSlide)[0].severity, Severity::Info);
    assert_eq!(
        of(&found, Code::LayoutOverflow)[0].severity,
        Severity::Warning
    );
    assert_eq!(reasons(&config), [vec![], kept.to_vec(), vec![]]);
    // The overflow is kept instead: the other element carries the reason.
    assert_eq!(
        reasons(&keeping("layout-overflow", "deck.tsx", "")),
        [kept.to_vec(), vec![], vec![]]
    );
    // An entry for another module keeps nothing here.
    assert_eq!(
        reasons(&keeping("layout-off-slide", "slides/plan.tsx", "")),
        [vec![], vec![], vec![]]
    );
}

/// A library component expands to several elements that all stand where the call was
/// written, so they share one element path: a kept finding marks the one element it was
/// found at, never the elements that happen to share its path.
#[test]
fn a_kept_finding_marks_the_element_of_a_library_call_it_was_found_at() {
    let slides = r#"    <Slide layout="title-content" key="a">
      <ChevronSteps key="flow" items={["plan", "a label too long to fit its chevron at all", "ship"]} stepHeight="1cm" position="absolute" inset="5cm auto auto 2cm" width="12cm" />
    </Slide>"#;
    let reasons = |config: &str| {
        let files = deck(slides, config);
        ["flow.0", "flow.1", "flow.2"].map(|key| reasons_of(&files, key))
    };
    let kept = vec![RenderReason::KeptWarning];
    // The steps are one call's expansion: one path for the three of them.
    let files = deck(slides, &keeping("layout-overflow", "deck.tsx", ""));
    let found = reviewed(&files);
    let over = of(&found, Code::LayoutOverflow);
    assert_eq!(over.len(), 1, "{over:#?}");
    assert_eq!(over[0].severity, Severity::Info);
    assert_eq!(
        over[0].element.as_ref().and_then(|e| e.key.as_deref()),
        Some("flow.1")
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let paths: BTreeSet<String> = slide_records(&built, &files, None)[0]
        .elements
        .iter()
        .filter_map(|e| e.site.as_ref()?.site.element.as_ref())
        .map(|e| e.path.to_string())
        .collect();
    assert_eq!(paths.len(), 1, "{paths:#?}");
    // Only the step whose text overflows carries the reason.
    assert_eq!(
        reasons(&keeping("layout-overflow", "deck.tsx", "")),
        [vec![], kept, vec![]]
    );
    assert_eq!(reasons("{}"), [vec![], vec![], vec![]]);
}

/// The first slide of the corpus deck `korean-paragraphs`, whose title is moved past the
/// slide's right edge, as the deck folder `import_pptx` reads it into, with a deck config
/// that keeps `layout-off-slide` for the slide's module.
fn imported_with_the_title_off_slide() -> Files {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/generated/korean-paragraphs.pptx");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap().into_owned();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name == "ppt/slides/slide1.xml" {
            let xml = String::from_utf8(data).unwrap();
            let moved = xml.replacen(
                r#"<a:off x="609600" y="457200"/>"#,
                r#"<a:off x="20000000" y="457200"/>"#,
                1,
            );
            assert_ne!(moved, xml, "the title's offset");
            data = moved.into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    let mut files = import_pptx(&out.finish().unwrap().into_inner())
        .unwrap()
        .files;
    files.insert(
        CONFIG.into(),
        keeping("layout-off-slide", "slides/slide1.tsx", "").into_bytes(),
    );
    common::pin(&mut files);
    files
}

/// The elements of the first slide that carry the kept-warning, by their location.
fn kept_locations(built: &Built, files: &Files) -> Vec<Vec<usize>> {
    slide_records(built, files, None)[0]
        .elements
        .iter()
        .filter(|e| e.render_reasons.contains(&RenderReason::KeptWarning))
        .map(|e| e.location.clone())
        .collect()
}

/// A finding is matched to the element it was found at, not to the element path its
/// diagnostic carries: an element with no written site (the build gave it none) is still
/// the one its kept finding marks. No deck of the repository yields such an element, so the
/// site of the imported title is taken out of the build.
#[test]
fn a_kept_finding_marks_an_imported_element_that_has_no_written_site() {
    let files = imported_with_the_title_off_slide();
    let mut built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let found = review(&built, &files, None);
    let off = of(&found, Code::LayoutOffSlide);
    assert_eq!(off.len(), 1, "{off:#?}");
    assert_eq!(off[0].severity, Severity::Info);
    assert!(off[0].message.contains("(kept: "), "{}", off[0].message);
    // The title is the first element of the slide, its body the second.
    assert_eq!(kept_locations(&built, &files), [vec![0]]);
    let sited = built.sites.shapes().count();
    let first = &mut Arc::make_mut(&mut built.sites).parts.units[0];
    *first = first
        .iter()
        .filter(|s| s.location != [0])
        .cloned()
        .collect();
    assert_eq!(built.sites.shapes().count(), sited - 1);
    // The finding is still kept, and still marks the title.
    let found = review(&built, &files, None);
    let off = of(&found, Code::LayoutOffSlide);
    assert_eq!(off.len(), 1, "{off:#?}");
    assert_eq!(off[0].severity, Severity::Info);
    assert_eq!(kept_locations(&built, &files), [vec![0]]);
}

#[test]
fn a_kept_overlap_gives_both_its_elements_the_kept_warning() {
    let slides = r#"    <Slide layout="title-content" key="a">
      <TextBox key="one" frame={{ x: "2cm", y: "2cm", width: "6cm", height: "2cm" }}><P><R>first</R></P></TextBox>
      <TextBox key="two" frame={{ x: "4cm", y: "3cm", width: "6cm", height: "2cm" }}><P><R>second</R></P></TextBox>
      <TextBox key="apart" frame={{ x: "20cm", y: "8cm", width: "6cm", height: "2cm" }}><P><R>alone</R></P></TextBox>
    </Slide>"#;
    let policy = r#""policy": { "overlap": "0.1cm" },"#;
    let reasons = |config: &str| {
        let files = deck(slides, config);
        ["one", "two", "apart"].map(|key| reasons_of(&files, key))
    };
    let kept = vec![RenderReason::KeptWarning];
    let config = keeping("layout-overlap", "deck.tsx", policy);
    let found = reviewed(&deck(slides, &config));
    assert_eq!(of(&found, Code::LayoutOverlap)[0].severity, Severity::Info);
    assert_eq!(reasons(&config), [kept.clone(), kept, vec![]]);
    assert_eq!(
        reasons(&keeping("layout-overflow", "deck.tsx", policy)),
        [vec![], vec![], vec![]]
    );
}

#[test]
fn a_kept_font_substituted_error_gives_its_element_the_kept_warning() {
    let fonts = common::app_fonts();
    let mut files = narrow_text_in("Century Gothic");
    let reasons = |files: &Files| {
        let built = build(files, ENTRY, Some(&fonts)).unwrap();
        reasons_in(&slide_records(&built, files, Some(&fonts)), "named")
    };
    assert_eq!(reasons(&files), []);
    files.insert(
        CONFIG.into(),
        keeping("font-substituted", "deck.tsx", "").into_bytes(),
    );
    common::pin(&mut files);
    let built = build(&files, ENTRY, Some(&fonts)).unwrap();
    let found = review(&built, &files, Some(&fonts));
    let errors: Vec<_> = of(&found, Code::FontSubstituted)
        .into_iter()
        .filter(|d| d.actual.as_deref() == Some("Century Gothic"))
        .collect();
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert_eq!(errors[0].severity, Severity::Info);
    assert_eq!(reasons(&files), [RenderReason::KeptWarning]);
}

#[test]
fn small_text_and_a_crowded_placeholder_are_density() {
    let slides = r#"    <Slide layout="title-content" key="a">
      <TextBox key="tiny" frame={{ x: "2cm", y: "2cm", width: "10cm", height: "2cm" }}><P><R size="8pt">fine print</R></P></TextBox>
      <Shape key="body" placeholder={{ type: "body", idx: 1 }}><P>one</P><P>two</P><P>three</P></Shape>
    </Slide>"#;
    assert!(of(&reviewed(&deck(slides, "{}")), Code::Density).is_empty());
    let files = deck(
        slides,
        r#"{ "policy": { "minFontSize": "10pt", "maxLines": 2 } }"#,
    );
    let found = reviewed(&files);
    let dense = of(&found, Code::Density);
    assert_eq!(dense.len(), 2, "{dense:#?}");
    at(dense[0], &files, "key=\"tiny\"");
    assert_eq!(dense[0].actual.as_deref(), Some("8pt"));
    at(dense[1], &files, "key=\"body\"");
    assert_eq!(dense[1].actual.as_deref(), Some("3 lines"));
}

#[test]
fn text_too_close_to_its_background_is_contrast_low_by_wcag_2() {
    let files = deck(
        &format!(
            r##"    <Slide layout="title-content" key="a">
      <Shape key="white" {BOX} fill="#FFFFFF" frame={{{{ x: "2cm", y: "2cm", width: "10cm", height: "3cm" }}}}><P><R size="14pt" color="#777777">grey</R></P></Shape>
      <Shape key="large" {BOX} fill="#FFFFFF" frame={{{{ x: "2cm", y: "6cm", width: "10cm", height: "3cm" }}}}><P><R size="24pt" color="#777777">grey</R></P></Shape>
      <TextBox key="on-card" frame={{{{ x: "14cm", y: "2cm", width: "5cm", height: "2cm" }}}}><P><R size="14pt" color="#EEEEEE">pale</R></P></TextBox>
      <Shape key="dark" {BOX} fill="#1F2937" frame={{{{ x: "20cm", y: "2cm", width: "8cm", height: "4cm" }}}} />
      <TextBox key="on-dark" frame={{{{ x: "21cm", y: "3cm", width: "5cm", height: "2cm" }}}}><P><R size="14pt" color="#FFFFFF">white</R></P></TextBox>
    </Slide>"##
        ),
        "{}",
    );
    let found = reviewed(&files);
    let low = of(&found, Code::ContrastLow);
    assert_eq!(low.len(), 2, "{low:#?}");
    // #777777 on white is 4.48, under 4.5 for 14pt text; at 24pt the threshold is 3.0.
    at(low[0], &files, "key=\"white\"");
    assert_eq!(low[0].actual.as_deref(), Some("4.48"));
    // The text box has no fill: the slide's white background stands behind it. The white
    // text on the dark card stands against the card.
    at(low[1], &files, "key=\"on-card\"");
    assert!(
        low[0].expected.iter().any(|e| e.contains("scheme")),
        "{:?}",
        low[0].expected
    );
}

#[test]
fn text_on_a_translucent_fill_is_judged_against_the_fill_mixed_with_what_is_below() {
    // 60% of #1F4E79 over the white page shows as #7995AF: #1A1A1A stands at 5.58 against
    // it and white at 3.12, where the opaque fill would give 1.9 and 8.9.
    let files = deck(
        &format!(
            r##"    <Slide layout="title-content" key="a">
      <Shape key="dark-text" {BOX} fill={{{{ rgb: "#1F4E79", alpha: "60%" }}}} frame={{{{ x: "2cm", y: "2cm", width: "10cm", height: "3cm" }}}}><P><R size="14pt" color="#1A1A1A">dark</R></P></Shape>
      <Shape key="white-text" {BOX} fill={{{{ rgb: "#1F4E79", alpha: "60%" }}}} frame={{{{ x: "2cm", y: "6cm", width: "10cm", height: "3cm" }}}}><P><R size="14pt" color="#FFFFFF">white</R></P></Shape>
      <Shape key="band" {BOX} fill="#000000" frame={{{{ x: "14cm", y: "2cm", width: "10cm", height: "3cm" }}}} />
      <Shape key="over-band" {BOX} fill={{{{ rgb: "#FFFFFF", alpha: "20%" }}}} frame={{{{ x: "14cm", y: "2cm", width: "10cm", height: "3cm" }}}}><P><R size="14pt" color="#FFFFFF">white on black</R></P></Shape>
    </Slide>"##
        ),
        "{}",
    );
    let found = reviewed(&files);
    let low = of(&found, Code::ContrastLow);
    assert_eq!(low.len(), 1, "{low:#?}");
    at(low[0], &files, "key=\"white-text\"");
    assert_eq!(low[0].actual.as_deref(), Some("3.12"));
}

#[test]
fn outlined_glyphs_are_judged_by_their_outline_where_it_stands_out_more() {
    let run = |key: &str, y: &str, ln: &str| {
        format!(
            r#"      <Shape key="{key}" {BOX} frame={{{{ x: "2cm", y: "{y}", width: "20cm", height: "3cm" }}}} txBody={{{{ bodyPr: true, lstStyle: true, p: [{{ r: [{{ rPr: {{ b: true, {ln}solidFill: {{ srgbClr: {{ val: "FFFFFF" }} }}, sz: 4000 }}, t: "white" }}] }}] }}}} />"#
        )
    };
    let files = deck(
        &format!(
            "    <Slide layout=\"title-content\" key=\"a\">\n{}\n{}\n    </Slide>",
            run(
                "outlined",
                "2cm",
                r#"ln: { solidFill: { srgbClr: { val: "1B2A4A" } }, w: 12700 }, "#
            ),
            run("bare", "6cm", "")
        ),
        "{}",
    );
    let found = reviewed(&files);
    let low = of(&found, Code::ContrastLow);
    assert_eq!(low.len(), 1, "{low:#?}");
    at(low[0], &files, "key=\"bare\"");
}

#[test]
fn one_theme_slot_pair_behind_low_contrast_on_two_elements_is_contrast_theme_slot() {
    let files = deck(
        &format!(
            r#"    <Slide layout="title-content" key="a">
      <Shape key="one" {BOX} fill={{{{ scheme: "lt1" }}}} frame={{{{ x: "2cm", y: "2cm", width: "10cm", height: "3cm" }}}}><P><R size="14pt" color={{{{ scheme: "accent3" }}}}>one</R></P></Shape>
      <Shape key="two" {BOX} fill={{{{ scheme: "lt1" }}}} frame={{{{ x: "2cm", y: "6cm", width: "10cm", height: "3cm" }}}}><P><R size="14pt" color={{{{ scheme: "accent3" }}}}>two</R></P></Shape>
    </Slide>"#
        ),
        "{}",
    );
    let found = reviewed(&files);
    assert!(of(&found, Code::ContrastLow).is_empty(), "{found:#?}");
    let slot = of(&found, Code::ContrastThemeSlot);
    assert_eq!(slot.len(), 1, "{slot:#?}");
    assert_eq!(slot[0].expected, ["accent3 on lt1", "2 elements"]);
    let source = slot[0].source.as_ref().expect("the theme's source");
    assert_eq!(source.file, "masters/corporate.tsx");
}

/// Reviews `files` with a memo and answers the first finding of `code` and the text it is about.
fn low_contrast(files: &Files, code: Code) -> (Diagnostic, LowContrast) {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let mut memo = ReviewMemo::default();
    let found = memo.review(
        &built,
        files,
        None,
        &mut DocumentFaces::default(),
        &mut InventoryCache::default(),
    );
    let finding = found.iter().find(|d| d.code == code).expect("the finding");
    let slide = (code == Code::ContrastLow).then_some(0);
    let low = memo.low_contrast(&built, slide, finding).expect("its text");
    for other in found.iter().filter(|d| d.code != code) {
        assert_eq!(memo.low_contrast(&built, Some(0), other), None, "{other:?}");
    }
    (Diagnostic::clone(finding), low)
}

#[test]
fn a_finding_of_low_contrast_names_its_words_and_the_colors_that_pass() {
    let slide = |words: &str| {
        deck(
            &format!(
                r##"    <Slide layout="title-content" key="a">
      <Shape key="one" {BOX} fill="#FFFFFF" frame={{{{ x: "2cm", y: "2cm", width: "10cm", height: "3cm" }}}}>{words}</Shape>
    </Slide>"##
            ),
            "{}",
        )
    };
    let part = r##"<P><R size="14pt" color="#1A1A1A">dark </R><Br /><R size="14pt" color="#EEEEEE">pale</R></P>"##;
    let (finding, low) = low_contrast(&slide(part), Code::ContrastLow);
    assert_eq!(
        Some(&low.element),
        finding.element.as_ref().map(|e| &e.path)
    );
    assert_eq!((low.slide, low.threshold), (0, 4.5));
    // The line break between the runs is a character of the paragraph.
    let words = LowWords {
        paragraph: 0,
        from: 6,
        to: 10,
    };
    assert_eq!(low.words, Some(words));
    assert!(low.passes([0x1A; 3]));
    assert!(!low.passes([0xEE; 3]));

    let whole = r##"<P><R size="14pt" color="#EEEEEE">pale</R></P>"##;
    let (_, low) = low_contrast(&slide(whole), Code::ContrastLow);
    assert_eq!(low.words, None);
}

#[test]
fn a_finding_of_a_theme_slot_pair_names_the_first_text_it_stands_behind() {
    let files = deck(
        &format!(
            r#"    <Slide layout="title-content" key="a">
      <TextBox key="clear" frame={{{{ x: "2cm", y: "2cm", width: "10cm", height: "3cm" }}}}><P>clear</P></TextBox>
    </Slide>
    <Slide layout="title-content" key="b">
      <Shape key="one" {BOX} fill={{{{ scheme: "lt1" }}}} frame={{{{ x: "2cm", y: "2cm", width: "10cm", height: "3cm" }}}}><P><R size="14pt" color={{{{ scheme: "accent3" }}}}>one</R></P></Shape>
      <Shape key="two" {BOX} fill={{{{ scheme: "lt1" }}}} frame={{{{ x: "2cm", y: "6cm", width: "10cm", height: "3cm" }}}}><P><R size="14pt" color={{{{ scheme: "accent3" }}}}>two</R></P></Shape>
    </Slide>"#
        ),
        "{}",
    );
    let (finding, low) = low_contrast(&files, Code::ContrastThemeSlot);
    let of = finding.element.as_ref().map(|e| e.component.as_str());
    assert_eq!(of, Some("Theme"));
    assert_eq!((low.slide, low.words), (1, None));
}

#[test]
fn hangul_spaced_past_the_policy_is_letter_spacing_cjk() {
    let slides = r#"    <Slide layout="title-content" key="a">
      <TextBox key="wide" frame={{ x: "2cm", y: "2cm", width: "20cm", height: "3cm" }}><P><R size="20pt" rPr={{ spc: 400 }}>넓은 자간</R></P></TextBox>
      <TextBox key="latin" frame={{ x: "2cm", y: "6cm", width: "20cm", height: "3cm" }}><P><R size="20pt" rPr={{ spc: 400 }}>wide latin</R></P></TextBox>
    </Slide>"#;
    assert!(of(&reviewed(&deck(slides, "{}")), Code::LetterSpacingCjk).is_empty());
    let files = deck(slides, r#"{ "policy": { "cjkLetterSpacing": "10%" } }"#);
    let found = reviewed(&files);
    let spaced = of(&found, Code::LetterSpacingCjk);
    assert_eq!(spaced.len(), 1, "{spaced:#?}");
    at(spaced[0], &files, "key=\"wide\"");
    assert_eq!(spaced[0].actual.as_deref(), Some("4pt"));
}

#[test]
fn lines_closer_than_the_policy_is_line_pitch_tight() {
    let slides = r#"    <Slide layout="title-content" key="a">
      <TextBox key="tight" frame={{ x: "2cm", y: "2cm", width: "4cm", height: "6cm" }}><P pPr={{ lnSpc: { spcPct: { val: 60000 } } }}><R size="20pt">one two three four five six</R></P></TextBox>
      <TextBox key="loose" frame={{ x: "8cm", y: "2cm", width: "4cm", height: "6cm" }}><P><R size="20pt">one two three four five six</R></P></TextBox>
    </Slide>"#;
    assert!(of(&reviewed(&deck(slides, "{}")), Code::LinePitchTight).is_empty());
    let files = deck(slides, r#"{ "policy": { "linePitchMin": 1 } }"#);
    let found = reviewed(&files);
    let tight = of(&found, Code::LinePitchTight);
    assert_eq!(tight.len(), 1, "{tight:#?}");
    at(tight[0], &files, "key=\"tight\"");
}

#[test]
fn edges_a_little_apart_are_alignment_drift_toward_the_one_most_share() {
    let slides = format!(
        r#"    <Slide layout="title-content" key="a">
      <Shape key="one" {BOX} frame={{{{ x: "2cm", y: "2cm", width: "4cm", height: "1cm" }}}} />
      <Shape key="two" {BOX} frame={{{{ x: "2cm", y: "4cm", width: "4cm", height: "1cm" }}}} />
      <Shape key="three" {BOX} frame={{{{ x: "2.1cm", y: "6cm", width: "4cm", height: "1cm" }}}} />
      <Shape key="far" {BOX} frame={{{{ x: "9cm", y: "8cm", width: "4cm", height: "1cm" }}}} />
    </Slide>"#
    );
    assert!(of(&reviewed(&deck(&slides, "{}")), Code::AlignmentDrift).is_empty());
    let files = deck(
        &slides,
        r#"{ "policy": { "alignmentTolerance": "0.2cm" } }"#,
    );
    let found = reviewed(&files);
    let drift = of(&found, Code::AlignmentDrift);
    assert_eq!(drift.len(), 1, "{drift:#?}");
    at(drift[0], &files, "key=\"three\"");
    assert_eq!(drift[0].expected, ["left 2cm", "right 6cm"]);
}

#[test]
fn a_size_of_no_role_used_past_the_allowance_is_size_unanchored_on_every_use() {
    let slides = r#"    <Slide layout="title-content" key="a">
      <TextBox key="one" frame={{ x: "2cm", y: "2cm", width: "10cm", height: "2cm" }}><P><R size="33pt">one</R></P></TextBox>
      <TextBox key="two" frame={{ x: "2cm", y: "5cm", width: "10cm", height: "2cm" }}><P><R size="33pt">two</R></P></TextBox>
      <TextBox key="kpi" frame={{ x: "2cm", y: "8cm", width: "10cm", height: "3cm" }}><P><R size="40pt">40</R></P></TextBox>
    </Slide>"#;
    let config = |allowance: usize| {
        format!(
            r#"{{ "policy": {{ "typography": {{ "roles": {{ "kpi": {{ "size": "40pt", "font": "major" }} }}, "sparseAllowance": {allowance} }} }} }}"#
        )
    };
    assert!(of(&reviewed(&deck(slides, &config(2))), Code::SizeUnanchored).is_empty());
    let files = deck(slides, &config(1));
    let found = reviewed(&files);
    let loose = of(&found, Code::SizeUnanchored);
    assert_eq!(loose.len(), 2, "{loose:#?}");
    at(loose[0], &files, "key=\"one\"");
    at(loose[1], &files, "key=\"two\"");
    assert_eq!(loose[0].expected, ["kpi 40pt"]);
}

/// A slide on the title-content layout titled `title`, its title frame `frame` when given.
fn titled(key: &str, title: &str, frame: Option<&str>) -> String {
    let frame = frame
        .map(|f| format!(" frame={{{{ {f} }}}}"))
        .unwrap_or_default();
    format!(
        "    <Slide layout=\"title-content\" key=\"{key}\">\n      <Shape key=\"title\" placeholder={{{{ type: \"title\" }}}}{frame}><P>{title}</P></Shape>\n    </Slide>"
    )
}

#[test]
fn a_placeholder_unlike_most_of_its_layouts_slides_is_style_divergent() {
    let slides = [
        titled("a", "A", None),
        titled("b", "B", None),
        titled(
            "c",
            "C",
            Some(r#"x: "3cm", y: "1cm", width: "20cm", height: "3cm""#),
        ),
        titled("d", "D", None),
    ]
    .join("\n");
    let files = deck(&slides, "{}");
    let found = reviewed(&files);
    let divergent = of(&found, Code::StyleDivergent);
    assert_eq!(divergent.len(), 1, "{divergent:#?}");
    assert_eq!(divergent[0].prop.as_deref(), Some("frame"));
    assert!(
        divergent[0].message.contains("slide \"c\""),
        "{}",
        divergent[0].message
    );
}

/// A slide whose title is `color` on `background` (the layout's when `None`).
fn coloured(key: &str, background: Option<&str>, color: &str) -> String {
    let background = background
        .map(|b| format!(" background=\"{b}\""))
        .unwrap_or_default();
    format!(
        "    <Slide layout=\"title-content\" key=\"{key}\"{background}>\n      <Shape key=\"title\" placeholder={{{{ type: \"title\" }}}}><P><R color=\"{color}\">{key}</R></P></Shape>\n    </Slide>"
    )
}

#[test]
fn a_text_color_is_compared_among_slides_whose_backgrounds_read_alike() {
    // White text on the one dark slide among light ones follows its background.
    let slides = [
        coloured("a", None, "#000000"),
        coloured("b", None, "#000000"),
        coloured("c", None, "#000000"),
        coloured("dark", Some("#1A1A2E"), "#FFFFFF"),
    ]
    .join("\n");
    let found = reviewed(&deck(&slides, "{}"));
    assert_eq!(of(&found, Code::StyleDivergent), Vec::<&Diagnostic>::new());
    // Black text on a dark slide among dark slides with white text does not.
    let slides = [
        coloured("a", Some("#1A1A2E"), "#FFFFFF"),
        coloured("b", Some("#0B0C10"), "#FFFFFF"),
        coloured("c", Some("#1A1A2E"), "#FFFFFF"),
        coloured("black", Some("#1A1A2E"), "#000000"),
        coloured("light", None, "#000000"),
    ]
    .join("\n");
    let found = reviewed(&deck(&slides, "{}"));
    let divergent = of(&found, Code::StyleDivergent);
    assert_eq!(divergent.len(), 1, "{divergent:#?}");
    assert_eq!(divergent[0].prop.as_deref(), Some("color"));
    assert!(
        divergent[0].message.contains("slide \"black\"")
            && divergent[0].message.contains("dark background"),
        "{}",
        divergent[0].message
    );
}

#[test]
fn a_frame_equal_to_the_inherited_one_is_override_redundant() {
    let slides = titled(
        "a",
        "A",
        Some(r#"x: "1.27cm", y: "0.76cm", width: "31.33cm", height: "3.18cm""#),
    );
    let files = deck(&slides, "{}");
    let found = reviewed(&files);
    let redundant = of(&found, Code::OverrideRedundant);
    assert_eq!(redundant.len(), 1, "{redundant:#?}");
    assert_eq!(redundant[0].severity, Severity::Info);
    assert_eq!(redundant[0].prop.as_deref(), Some("frame"));
}

#[test]
fn slides_of_one_structure_in_a_row_are_a_repetition_run() {
    let slides = ["a", "b", "c"]
        .iter()
        .map(|k| titled(k, k, None))
        .chain(std::iter::once(
            r#"    <Slide layout="title-content" key="d"><Shape key="body" placeholder={{ type: "body", idx: 1 }}><P>body</P></Shape></Slide>"#
                .to_string(),
        ))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(of(&reviewed(&deck(&slides, "{}")), Code::RepetitionRun).is_empty());
    let files = deck(
        &slides,
        r#"{ "policy": { "repetition": { "runLength": 3 } } }"#,
    );
    let found = reviewed(&files);
    let runs = of(&found, Code::RepetitionRun);
    assert_eq!(runs.len(), 1, "{runs:#?}");
    assert_eq!(runs[0].actual.as_deref(), Some("3 slides"));
    at(runs[0], &files, "key=\"a\"");
    let files = deck(
        &slides,
        r#"{ "policy": { "repetition": { "runLength": 4 } } }"#,
    );
    assert!(of(&reviewed(&files), Code::RepetitionRun).is_empty());
}

#[test]
fn a_breathing_slide_past_the_policy_is_rhythm_breathing_dense() {
    let slides = [
        r#"    <Slide layout="title-content" key="rest"><Shape key="body" placeholder={{ type: "body", idx: 1 }}><P>one</P><P>two</P><P>three</P></Shape></Slide>"#,
        r#"    <Slide layout="title-content" key="dense"><Shape key="body" placeholder={{ type: "body", idx: 1 }}><P>one</P><P>two</P><P>three</P></Shape></Slide>"#,
    ]
    .join("\n");
    let plan = r#"{ "audience": "a", "purpose": "p", "outcome": "o", "coreMessage": "c",
             "delivery": "presented", "readingMode": "balanced",
             "slides": [ { "key": "rest", "title": "Rest", "coreMessage": "c", "rhythm": "breathing" },
                         { "key": "dense", "title": "Dense", "coreMessage": "c" } ] }"#;
    let mut files = deck(
        &slides,
        r#"{ "policy": { "rhythm": { "breathing": { "maxLines": 2 } } } }"#,
    );
    assert!(of(&reviewed(&files), Code::RhythmBreathingDense).is_empty());
    // The plan file among the deck's files gives the rhythm.
    files.insert(PLAN.into(), plan.as_bytes().to_vec());
    let found = reviewed(&files);
    let dense = of(&found, Code::RhythmBreathingDense);
    assert_eq!(dense.len(), 1, "{dense:#?}");
    at(dense[0], &files, "key=\"rest\"");
    assert_eq!(dense[0].actual.as_deref(), Some("3 lines"));
}

#[test]
fn a_deck_with_no_policy_runs_only_the_checks_with_no_threshold() {
    let files = folder("../../testing/decks/quarterly");
    let found = reviewed(&files);
    let codes: BTreeSet<Code> = found.iter().map(|d| d.code).collect();
    for code in [
        Code::Density,
        Code::LayoutOverlap,
        Code::LetterSpacingCjk,
        Code::LinePitchTight,
        Code::AlignmentDrift,
        Code::SizeUnanchored,
        Code::RepetitionRun,
        Code::RhythmBreathingDense,
    ] {
        assert!(
            !codes.contains(&code),
            "{code} ran with no policy: {found:#?}"
        );
    }
}

const DECORATIVE: &str =
    r#"{ uri: "{C183D7F6-B498-43B3-948B-1728B52AA6E4}", decorative: { val: true } }"#;

/// `files` with a plan file whose slides are `(key, extra members)`.
fn planned(mut files: Files, slides: &[(&str, &str)]) -> Files {
    let slides: Vec<String> = slides
        .iter()
        .map(|(key, extra)| {
            format!(r#"{{ "key": "{key}", "title": "{key}", "coreMessage": "c"{extra} }}"#)
        })
        .collect();
    let plan = format!(
        r#"{{ "audience": "a", "purpose": "p", "outcome": "o", "coreMessage": "c",
             "delivery": "presented", "readingMode": "balanced", "slides": [ {} ] }}"#,
        slides.join(", ")
    );
    files.insert(PLAN.into(), plan.into_bytes());
    files
}

/// A slide on the title-content layout holding a title and `body`.
fn with_title(key: &str, body: &str) -> String {
    format!(
        "    <Slide layout=\"title-content\" key=\"{key}\">\n      <Shape key=\"title\" placeholder={{{{ type: \"title\" }}}}><P>{key}</P></Shape>\n{body}\n    </Slide>"
    )
}

#[test]
fn a_picture_chart_or_textless_shape_with_neither_alt_text_nor_a_mark_is_alt_text_missing() {
    let slides = with_title(
        "a",
        &format!(
            r#"      <Picture key="bare" src="img/logo.png" frame={{{{ x: "2cm", y: "4cm", width: "3cm", height: "3cm" }}}} />
      <Picture key="described" src="img/logo.png" frame={{{{ x: "6cm", y: "4cm", width: "3cm", height: "3cm" }}}} nvPicPr={{{{ cNvPicPr: true, cNvPr: {{ name: "d", descr: "The company logo" }}, nvPr: true }}}} />
      <Picture key="marked" src="img/logo.png" frame={{{{ x: "10cm", y: "4cm", width: "3cm", height: "3cm" }}}} nvPicPr={{{{ cNvPicPr: true, cNvPr: {{ name: "m", extLst: {{ ext: [{DECORATIVE}] }} }}, nvPr: true }}}} />
      <Picture key="blank" src="img/logo.png" frame={{{{ x: "14cm", y: "4cm", width: "3cm", height: "3cm" }}}} nvPicPr={{{{ cNvPicPr: true, cNvPr: {{ name: "b", descr: "  " }}, nvPr: true }}}} />
      <Shape key="plain" {BOX} frame={{{{ x: "2cm", y: "8cm", width: "3cm", height: "3cm" }}}} />
      <Shape key="worded" {BOX} frame={{{{ x: "6cm", y: "8cm", width: "3cm", height: "3cm" }}}}><P><R>words</R></P></Shape>
      <Shape key="marked-shape" {BOX} frame={{{{ x: "10cm", y: "8cm", width: "3cm", height: "3cm" }}}} nvSpPr={{{{ cNvPr: {{ extLst: {{ ext: [{DECORATIVE}] }} }} }}}} />
      <BarChart key="chart" frame={{{{ x: "2cm", y: "12cm", width: "10cm", height: "5cm" }}}} categories={{["Q1", "Q2"]}} series={{[{{ name: "A", values: [1, 2] }}]}} />"#
        ),
    );
    let files = deck(&slides, "{}");
    let found = reviewed(&files);
    let missing = of(&found, Code::AltTextMissing);
    // BarChart takes `descr`, so its frame is reported too.
    assert_eq!(missing.len(), 4, "{missing:#?}");
    at(missing[0], &files, "key=\"bare\"");
    at(missing[1], &files, "key=\"blank\"");
    at(missing[2], &files, "key=\"plain\"");
    at(missing[3], &files, "key=\"chart\"");
    assert_eq!(missing[0].severity, Severity::Warning);
}

#[test]
fn a_graphic_frame_without_alt_text_is_alt_text_missing() {
    let table = |descr: &str| {
        format!(
            r#"      <GraphicFrame key="t" frame={{{{ x: "2cm", y: "4cm", width: "8cm", height: "2cm" }}}} {descr}>
        <Table tblPr={{{{ firstRow: true }}}}>
          <TableColumn w="4cm" /><TableColumn w="4cm" />
          <TableRow h="1cm"><TableCell><P>a</P></TableCell><TableCell><P>b</P></TableCell></TableRow>
          <TableRow h="1cm"><TableCell><P>c</P></TableCell><TableCell><P>d</P></TableCell></TableRow>
        </Table>
      </GraphicFrame>"#
        )
    };
    let found = reviewed(&deck(&with_title("a", &table("")), "{}"));
    assert_eq!(of(&found, Code::AltTextMissing).len(), 1, "{found:#?}");
    let described = table(
        r#"nvGraphicFramePr={{ cNvGraphicFramePr: true, cNvPr: { name: "t", descr: "Sales by region" }, nvPr: true }}"#,
    );
    let found = reviewed(&deck(&with_title("a", &described), "{}"));
    assert!(of(&found, Code::AltTextMissing).is_empty(), "{found:#?}");
}

#[test]
fn a_slide_without_a_title_or_with_an_empty_one_is_slide_title_missing() {
    let slides = [
        with_title("has", ""),
        r#"    <Slide layout="title-content" key="none"><Shape key="body" placeholder={{ type: "body", idx: 1 }}><P>text</P></Shape></Slide>"#.to_string(),
        r#"    <Slide layout="title-content" key="blank"><Shape key="title" placeholder={{ type: "title" }}><P> </P></Shape></Slide>"#.to_string(),
        r#"    <Slide layout="title-content" key="hidden" show={false}><Shape key="body" placeholder={{ type: "body", idx: 1 }}><P>text</P></Shape></Slide>"#.to_string(),
    ]
    .join("\n");
    let files = deck(&slides, "{}");
    let found = reviewed(&files);
    let missing = of(&found, Code::SlideTitleMissing);
    assert_eq!(missing.len(), 3, "{missing:#?}");
    at(missing[0], &files, "key=\"none\"");
    at(
        missing[1],
        &files,
        "key=\"title\" placeholder={{ type: \"title\" }}><P> </P>",
    );
    at(missing[2], &files, "key=\"hidden\"");
}

#[test]
fn a_title_equal_to_an_earlier_one_after_normalizing_whitespace_is_slide_title_duplicate_on_the_later_slide()
 {
    let slides = [
        r#"    <Slide layout="title-content" key="a"><Shape key="title" placeholder={{ type: "title" }}><P>Quarterly report</P></Shape></Slide>"#,
        r#"    <Slide layout="title-content" key="b"><Shape key="title" placeholder={{ type: "title" }}><P>Other</P></Shape></Slide>"#,
        r#"    <Slide layout="title-content" key="c"><Shape key="title" placeholder={{ type: "title" }}><P>  Quarterly   report </P></Shape></Slide>"#,
        r#"    <Slide layout="title-content" key="d"><Shape key="title" placeholder={{ type: "title" }}><P>Quarterly report</P></Shape></Slide>"#,
    ]
    .join("\n");
    let files = deck(&slides, "{}");
    let found = reviewed(&files);
    let dup = of(&found, Code::SlideTitleDuplicate);
    assert_eq!(dup.len(), 2, "{dup:#?}");
    assert_eq!(dup[0].severity, Severity::Info);
    at(dup[0], &files, "key=\"c\"");
    at(dup[1], &files, "key=\"d\"");
    assert!(dup[0].message.contains("\"a\""), "{}", dup[0].message);
}

const RIGHT: &str = r#"frame={{ x: "18cm", y: "4cm", width: "6cm", height: "2cm" }}"#;
const LEFT: &str = r#"frame={{ x: "2cm", y: "4.4cm", width: "6cm", height: "2cm" }}"#;

#[test]
fn text_elements_written_in_another_order_than_they_read_are_reading_order() {
    let slide = |first: &str, second: &str| {
        with_title(
            "a",
            &format!(
                "      <TextBox key=\"one\" {first}><P>one</P></TextBox>\n      <TextBox key=\"two\" {second}><P>two</P></TextBox>"
            ),
        )
    };
    // The lines stand within half the lower height of each other: one line, read left to right.
    let files = deck(&slide(RIGHT, LEFT), "{}");
    let found = reviewed(&files);
    let order = of(&found, Code::ReadingOrder);
    assert_eq!(order.len(), 1, "{order:#?}");
    at(order[0], &files, "key=\"one\"");
    assert!(
        of(
            &reviewed(&deck(&slide(LEFT, RIGHT), "{}")),
            Code::ReadingOrder
        )
        .is_empty()
    );
    // A second line below reads after the first whatever its x.
    let below = r#"frame={{ x: "2cm", y: "8cm", width: "6cm", height: "2cm" }}"#;
    assert!(
        of(
            &reviewed(&deck(&slide(RIGHT, below), "{}")),
            Code::ReadingOrder
        )
        .is_empty()
    );
    let found = reviewed(&deck(&slide(below, RIGHT), "{}"));
    assert_eq!(of(&found, Code::ReadingOrder).len(), 1, "{found:#?}");
    // A right-to-left deck reads each line from the right.
    let mut files = deck(&slide(RIGHT, LEFT), "{}");
    let entry = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    files.insert(
        "deck.tsx".into(),
        entry
            .replacen("<Presentation ", "<Presentation rtl ", 1)
            .into_bytes(),
    );
    assert!(of(&reviewed(&files), Code::ReadingOrder).is_empty());
}

#[test]
fn items_filled_in_order_read_as_written_and_reversed_items_do_not() {
    let row = |direction: &str| {
        with_title(
            "a",
            &format!(
                r#"      <Box key="row" position="absolute" inset="4cm auto auto 1cm" width="30cm" flexDirection="{direction}" gap="1cm">
        <TextBox key="one" width="6cm" height="2cm"><P>one</P></TextBox>
        <TextBox key="two" width="6cm" height="2cm"><P>two</P></TextBox>
      </Box>"#
            ),
        )
    };
    let found = reviewed(&deck(&row("row"), "{}"));
    assert!(of(&found, Code::ReadingOrder).is_empty(), "{found:#?}");
    let files = deck(&row("row-reverse"), "{}");
    let found = reviewed(&files);
    let order = of(&found, Code::ReadingOrder);
    assert_eq!(order.len(), 1, "{found:#?}");
    at(order[0], &files, "key=\"one\"");
}

/// Each text not written where it reads is named, not only the first the finding points at, and
/// what a layout fills in order is not. The layout's containers are told apart from the free
/// elements beside them, by how they seat what they hold.
#[test]
fn every_text_not_written_where_it_reads_is_named_beside_the_layouts() {
    let text = |key: &str, x: u32, y: u32| {
        format!(
            r#"      <TextBox key="{key}" frame={{{{ x: "{x}cm", y: "{y}cm", width: "6cm", height: "1cm" }}}}><P>{key}</P></TextBox>
"#
        )
    };
    let cards = r#"      <Box key="cards" position="absolute" inset="6cm auto auto 1cm" width="20cm" display="grid" gridTemplateColumns="1fr 1fr" gap="1cm">
        <Box flexDirection="column"><TextBox key="a" height="2cm"><P>a</P></TextBox></Box>
        <TextBox key="b" height="2cm"><P>b</P></TextBox>
      </Box>
      <Box key="notes" position="absolute" inset="10cm auto auto 1cm" width="20cm" flexDirection="column">
        <TextBox key="c" height="1cm"><P>c</P></TextBox>
      </Box>
"#;
    let slide = [
        text("lead", 1, 3),
        text("source", 1, 17),
        cards.to_owned(),
        text("badge", 1, 5),
    ]
    .concat();
    let files = deck(&with_title("a", &slide), "{}");
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let mut memo = ReviewMemo::default();
    let found = memo.review(
        &built,
        &files,
        None,
        &mut DocumentFaces::default(),
        &mut InventoryCache::default(),
    );
    let order: Vec<_> = found
        .iter()
        .filter(|d| d.code == Code::ReadingOrder)
        .collect();
    assert_eq!(order.len(), 1, "{order:#?}");
    let named = memo.out_of_order(&built, 0);
    assert_eq!(named.len(), 2, "{named:#?}");
    assert_eq!(
        Some(&named[0]),
        order[0].element.as_ref().map(|e| &e.path),
        "the first is the finding's"
    );
    let groups: Vec<(LayoutKind, usize)> = layout_groups(&built, 0)
        .iter()
        .map(|g| (g.kind, g.items.len()))
        .collect();
    assert_eq!(groups, [(LayoutKind::Grid, 2), (LayoutKind::Column, 1)]);
    let placed: usize = groups.iter().map(|(_, items)| items).sum();
    assert_eq!(layout_placed(&built, 0).len(), placed);
}

#[test]
fn a_table_with_two_text_rows_and_no_header_row_is_table_header_missing() {
    let table = |first_row: bool, second_text: &str| {
        with_title(
            "a",
            &format!(
                r#"      <GraphicFrame key="t" frame={{{{ x: "2cm", y: "4cm", width: "8cm", height: "2cm" }}}} nvGraphicFramePr={{{{ cNvGraphicFramePr: true, cNvPr: {{ name: "t", descr: "d" }}, nvPr: true }}}}>
        <Table tblPr={{{{ firstRow: {first_row} }}}}>
          <TableColumn w="8cm" />
          <TableRow h="1cm"><TableCell><P>head</P></TableCell></TableRow>
          <TableRow h="1cm"><TableCell><P>{second_text}</P></TableCell></TableRow>
        </Table>
      </GraphicFrame>"#
            ),
        )
    };
    let files = deck(&table(false, "cell"), "{}");
    let found = reviewed(&files);
    let missing = of(&found, Code::TableHeaderMissing);
    assert_eq!(missing.len(), 1, "{found:#?}");
    at(missing[0], &files, "key=\"t\"");
    assert!(
        of(
            &reviewed(&deck(&table(true, "cell"), "{}")),
            Code::TableHeaderMissing
        )
        .is_empty()
    );
    // One row with text is no table of records.
    assert!(
        of(
            &reviewed(&deck(&table(false, ""), "{}")),
            Code::TableHeaderMissing
        )
        .is_empty()
    );
}

fn comparison(widths: (&str, &str), grow: bool) -> String {
    let (left, right) = widths;
    let size = |w: &str| {
        if grow {
            r#"flexGrow={1} flexBasis={0}"#.to_string()
        } else {
            format!(r#"width="{w}""#)
        }
    };
    with_title(
        "a",
        &format!(
            r#"      <Box key="row" position="absolute" inset="4cm auto auto 1cm" width="30cm" flexDirection="row" gap="1cm">
        <TextBox key="left" {} height="3cm"><P>left</P></TextBox>
        <TextBox key="right" {} height="3cm"><P>right</P></TextBox>
      </Box>"#,
            size(left),
            size(right)
        ),
    )
}

#[test]
fn compared_items_of_unequal_width_are_comparison_unequal_only_on_an_equal_comparison_slide() {
    let config = r#"{ "policy": { "alignmentTolerance": "0.2cm" } }"#;
    let unequal = comparison(("10cm", "14cm"), false);
    let intent = |extra: &str| planned(deck(&unequal, config), &[("a", extra)]);
    let files = intent(r#", "intent": "equal-comparison""#);
    let found = reviewed(&files);
    let flagged = of(&found, Code::ComparisonUnequal);
    assert_eq!(flagged.len(), 1, "{flagged:#?}");
    at(flagged[0], &files, "key=\"left\"");
    assert_eq!(flagged[0].expected, ["flexGrow: 1", "flexBasis: 0"]);
    // No intent, or another one: the check does not run.
    assert!(of(&reviewed(&intent("")), Code::ComparisonUnequal).is_empty());
    assert!(
        of(
            &reviewed(&intent(r#", "intent": "focal-claim""#)),
            Code::ComparisonUnequal
        )
        .is_empty()
    );
    // A difference within the tolerance, and widths the row shares out, are equal.
    let near = planned(
        deck(&comparison(("10cm", "10.1cm"), false), config),
        &[("a", r#", "intent": "equal-comparison""#)],
    );
    assert!(of(&reviewed(&near), Code::ComparisonUnequal).is_empty());
    let shared = planned(
        deck(&comparison(("", ""), true), config),
        &[("a", r#", "intent": "equal-comparison""#)],
    );
    assert!(of(&reviewed(&shared), Code::ComparisonUnequal).is_empty());
    // With no tolerance in the policy the widths are not compared.
    let none = planned(
        deck(&unequal, "{}"),
        &[("a", r#", "intent": "equal-comparison""#)],
    );
    assert!(of(&reviewed(&none), Code::ComparisonUnequal).is_empty());
}

#[test]
fn compared_items_of_another_structure_are_comparison_unequal() {
    let slide = with_title(
        "a",
        r#"      <Box key="row" position="absolute" inset="4cm auto auto 1cm" width="30cm" flexDirection="row" gap="1cm">
        <TextBox key="left" flexGrow={1} flexBasis={0} height="3cm"><P>left</P></TextBox>
        <Box key="right" flexGrow={1} flexBasis={0} flexDirection="column">
          <TextBox key="inner" height="3cm"><P>right</P></TextBox>
        </Box>
      </Box>"#,
    );
    let files = planned(
        deck(&slide, "{}"),
        &[("a", r#", "intent": "equal-comparison""#)],
    );
    let found = reviewed(&files);
    let flagged = of(&found, Code::ComparisonUnequal);
    assert_eq!(flagged.len(), 1, "{found:#?}");
    assert!(
        flagged[0].message.contains("structure"),
        "{}",
        flagged[0].message
    );
}

#[test]
fn two_elements_drawing_the_largest_size_outside_the_title_are_focus_competing_on_a_focal_claim_slide()
 {
    let slide = |second: &str| {
        with_title(
            "a",
            &format!(
                r#"      <TextBox key="claim" frame={{{{ x: "2cm", y: "4cm", width: "20cm", height: "3cm" }}}}><P><R size="32pt">claim</R></P></TextBox>
      <TextBox key="rival" frame={{{{ x: "2cm", y: "8cm", width: "20cm", height: "3cm" }}}}><P><R size="{second}">rival</R></P></TextBox>"#
            ),
        )
    };
    let planned_claim =
        |slide: &str| planned(deck(slide, "{}"), &[("a", r#", "intent": "focal-claim""#)]);
    let files = planned_claim(&slide("32pt"));
    let found = reviewed(&files);
    let competing = of(&found, Code::FocusCompeting);
    assert_eq!(competing.len(), 2, "{competing:#?}");
    at(competing[0], &files, "key=\"claim\"");
    at(competing[1], &files, "key=\"rival\"");
    assert!(
        of(
            &reviewed(&planned_claim(&slide("20pt"))),
            Code::FocusCompeting
        )
        .is_empty()
    );
    // Without the intent the slide is not held to one claim.
    assert!(of(&reviewed(&deck(&slide("32pt"), "{}")), Code::FocusCompeting).is_empty());
}

/// A deck of `count` slides on the title-content layout, each with a title and a picture.
fn pictures(count: usize) -> Files {
    let slides: Vec<String> = (0..count)
        .map(|n| {
            with_title(
                &format!("s{n}"),
                r#"      <Picture key="pic" src="img/logo.png" frame={{ x: "2cm", y: "4cm", width: "3cm", height: "3cm" }} />"#,
            )
        })
        .collect();
    deck(&slides.join("\n"), "{}")
}

#[test]
fn an_edit_checks_again_only_the_slide_it_changes() {
    let fonts = common::app_fonts();
    let mut files = pictures(4);
    let built_before = build(&files, ENTRY, Some(&fonts)).unwrap();
    let mut cache = InventoryCache::default();
    cached_and_fresh(&built_before, &files, &fonts, &mut cache);
    assert_eq!(cache.checked(), 4);
    cached_and_fresh(&built_before, &files, &fonts, &mut cache);
    assert_eq!(cache.checked(), 4, "every slide taken from the cache");
    // Alt text added to one slide's picture: that slide alone is checked again, and the
    // findings are the ones a fresh reading gives.
    let source = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    let edited = source.replacen(
        "<Picture key=\"pic\" src=\"img/logo.png\"",
        "<Picture key=\"pic\" nvPicPr={{ cNvPicPr: true, cNvPr: { name: \"p\", descr: \"Logo\" }, nvPr: true }} src=\"img/logo.png\"",
        1,
    );
    assert_ne!(source, edited);
    files.insert("deck.tsx".into(), edited.into_bytes());
    let built_after = build(&files, ENTRY, Some(&fonts)).unwrap();
    cached_and_fresh(&built_after, &files, &fonts, &mut cache);
    assert_eq!(cache.checked(), 5);
    let found = review(&built_after, &files, Some(&fonts));
    assert_eq!(of(&found, Code::AltTextMissing).len(), 3, "{found:#?}");
    // A change of the intent a slide is planned with checks that slide again.
    let files = planned(files, &[("s0", r#", "intent": "focal-claim""#)]);
    let built_after = build(&files, ENTRY, Some(&fonts)).unwrap();
    cached_and_fresh(&built_after, &files, &fonts, &mut cache);
    assert_eq!(cache.checked(), 6);
}

#[test]
fn alt_text_and_the_decorative_mark_are_props_of_every_element_that_needs_them() {
    let body = |picture: &str, chart: &str, frame: &str, shape: &str, diagram: &str| {
        with_title(
            "a",
            &format!(
                r#"      <Picture key="pic" src="img/logo.png" frame={{{{ x: "2cm", y: "4cm", width: "3cm", height: "3cm" }}}} {picture} />
      <BarChart key="chart" frame={{{{ x: "2cm", y: "8cm", width: "10cm", height: "5cm" }}}} categories={{["Q1", "Q2"]}} series={{[{{ name: "A", values: [1, 2] }}]}} {chart} />
      <GraphicFrame key="t" frame={{{{ x: "14cm", y: "4cm", width: "8cm", height: "2cm" }}}} {frame}>
        <Table tblPr={{{{ firstRow: true }}}}>
          <TableColumn w="8cm" />
          <TableRow h="1cm"><TableCell><P>head</P></TableCell></TableRow>
          <TableRow h="1cm"><TableCell><P>cell</P></TableCell></TableRow>
        </Table>
      </GraphicFrame>
      <Shape key="plain" {BOX} frame={{{{ x: "14cm", y: "8cm", width: "3cm", height: "3cm" }}}} {shape} />
      <SmartArt key="steps" frame={{{{ x: "14cm", y: "12cm", width: "10cm", height: "4cm" }}}} items={{["a", "b"]}} {diagram} />"#
            ),
        )
    };
    let count = |slide: String| {
        let mut files = deck(&slide, "{}");
        let entry = String::from_utf8(files["deck.tsx"].clone()).unwrap();
        files.insert(
            "deck.tsx".into(),
            entry
                .replacen("// typecore: imported\n", "", 1)
                .into_bytes(),
        );
        let found = reviewed(&files);
        of(&found, Code::AltTextMissing).len()
    };
    assert_eq!(count(body("", "", "", "", "")), 5);
    let described = body(
        r#"descr="Logo""#,
        r#"descr="Revenue""#,
        r#"descr="Table""#,
        r#"descr="Box""#,
        r#"descr="Steps""#,
    );
    assert_eq!(count(described), 0);
    // The library chart takes `descr` only.
    let marked = body(
        "decorative",
        r#"descr="Revenue""#,
        "decorative",
        "decorative",
        "decorative",
    );
    assert_eq!(count(marked), 0);
}
