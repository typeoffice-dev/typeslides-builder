//! Effects on ranges of a shape's paragraphs (`p:txEl`, `p:pRg`): the paragraph builds
//! PowerPoint writes, drawn from the slide at rest the render draws with its text ranges.

use std::path::PathBuf;
use std::sync::Arc;

use typecore_font::default_font_mapping;
use typecore_font::{AppFonts, CjkPlatform, DirectorySource, FontReport, deck_resolver};
use typeslides_model::deck::Deck;
use typeslides_render::{RenderOptions, TextFonts, paragraph_key, render_slide};

use crate::tests::{deck, effect, holds, show_to, slide_xml, timing};
use crate::{At, Frame, SlideTimeline, play};

/// The directory the app font set is cached in (TypeCORE's `scripts/fetch-fonts.py`).
fn app_font_dir() -> PathBuf {
    typecore_font::env::FONTS.get().map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        PathBuf::from,
    )
}

/// The slide at `index` drawn at rest with the app font set, its paragraphs in groups of their
/// own when `ranges`.
pub(crate) fn rest(deck: &Deck, index: usize, ranges: bool) -> Frame {
    with_fonts(|text| {
        let options = RenderOptions {
            text: Some(text),
            text_ranges: ranges,
            ..RenderOptions::default()
        };
        Frame::at_rest(render_slide(deck, index, &options).expect("renders"))
    })
}

/// What `draw` answers given the app font set to draw text in.
pub(crate) fn with_fonts<T>(draw: impl FnOnce(TextFonts<'_>) -> T) -> T {
    let app = AppFonts::checked(DirectorySource::new(app_font_dir()))
        .expect("the app font set reads a face; run TypeCORE's scripts/fetch-fonts.py");
    let report = Arc::new(FontReport::new());
    let resolver = deck_resolver(&[], &Arc::new(app), &report).expect("no deck faces to parse");
    let mapping = default_font_mapping();
    draw(TextFonts {
        resolver: &resolver,
        mapping: &mapping,
        platform: CjkPlatform::MacOs,
    })
}

/// A text box `spid` across most of the slide holding `paragraphs`, left aligned.
pub(crate) fn text_box(spid: u32, paragraphs: &[&str]) -> String {
    let e = 12_700;
    let body: String = paragraphs
        .iter()
        .map(|t| {
            format!(
                r#"<a:p><a:pPr algn="l"/><a:r><a:rPr lang="en-US" sz="5400" b="1"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:latin typeface="Calibri"/></a:rPr><a:t>{t}</a:t></a:r></a:p>"#
            )
        })
        .collect();
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{spid}" name="text {spid}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap="square" anchor="t"><a:noAutofit/></a:bodyPr><a:lstStyle/>{body}</p:txBody></p:sp>"#,
        120 * e,
        60 * e,
        720 * e,
        420 * e
    )
}

/// The `p:tgtEl` of paragraphs `first` to `last` of shape `spid`.
pub(crate) fn paragraphs(spid: u32, first: usize, last: usize) -> String {
    format!(
        r#"<p:tgtEl><p:spTgt spid="{spid}"><p:txEl><p:pRg st="{first}" end="{last}"/></p:txEl></p:spTgt></p:tgtEl>"#
    )
}

/// The fade entrance PowerPoint writes for one paragraph of a build by paragraph.
pub(crate) fn fade_paragraph(id: u32, spid: u32, paragraph: usize) -> String {
    let target = paragraphs(spid, paragraph, paragraph);
    effect(
        id,
        10,
        "entr",
        "clickEffect",
        &format!(
            r#"{}<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{}" dur="1000"/>{target}</p:cBhvr></p:animEffect>"#,
            show_to(id + 1, &target),
            id + 2
        ),
    )
}

/// A slide whose text box's two paragraphs fade in one click each.
fn built_by_paragraph() -> Deck {
    deck(&[slide_xml(
        &text_box(2, &["Alpha", "Bravo charlie delta"]),
        "308080",
        "",
        &timing(&[
            vec![fade_paragraph(10, 2, 0)],
            vec![fade_paragraph(20, 2, 1)],
        ]),
    )])
}

#[test]
fn a_build_by_paragraph_shows_each_paragraph_on_its_click() {
    let d = built_by_paragraph();
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    assert!(tl.unplayed().is_empty(), "{:?}", tl.unplayed());
    assert_eq!(tl.steps(), 3, "step 0 and a click a paragraph");
    let frame = rest(&d, 0, true);
    let shape = tl.targets()["2"].key.clone();
    let (first, second) = (paragraph_key(&shape, 0), paragraph_key(&shape, 1));
    assert!(holds(&frame.list, &first) && holds(&frame.list, &second));

    let start = play(&frame, &tl, &At::step(0, 0)).expect("plays");
    assert!(start.approximated.is_empty(), "{:?}", start.approximated);
    assert!(holds(&start.frame.list, &shape), "the shape itself stays");
    assert!(!holds(&start.frame.list, &first) && !holds(&start.frame.list, &second));

    let one = play(&frame, &tl, &At::step(1, 1000)).expect("plays");
    assert!(holds(&one.frame.list, &first) && !holds(&one.frame.list, &second));
    let two = play(&frame, &tl, &At::step(2, 1000)).expect("plays");
    assert!(holds(&two.frame.list, &first) && holds(&two.frame.list, &second));
}

#[test]
fn a_paragraph_rests_in_the_box_of_its_words() {
    let d = built_by_paragraph();
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let frame = rest(&d, 0, true);
    let state = tl.state_in(&frame, &At::step(1, 500));
    let alpha = &state.shapes["2#p0-0"];
    let shape = tl.targets()["2"].rest;
    // "Alpha" in 54 pt bold Calibri is about 140 pt wide, far less than the 720 pt box, and
    // stands at its left inset; its box reaches 1.3 em above the baseline and 0.9 em below.
    let px = 96.0 / 72.0;
    assert!(alpha.w > 100.0 * px && alpha.w < 180.0 * px, "{}", alpha.w);
    assert!((alpha.h - 2.2 * 54.0 * px).abs() < 0.5, "{}", alpha.h);
    let left = alpha.cx - alpha.w / 2.0;
    assert!(
        (left - (shape.cx - shape.w / 2.0 + 7.2 * px)).abs() < 4.0,
        "{left}"
    );
    assert_eq!(alpha.filters.len(), 1, "fading in");
}

#[test]
fn a_range_its_drawing_does_not_hold_apart_is_reported() {
    let d = built_by_paragraph();
    let tl = SlideTimeline::read(&d, 0).expect("reads");
    let played = play(&rest(&d, 0, false), &tl, &At::step(1, 500)).expect("plays");
    assert!(
        played
            .approximated
            .iter()
            .any(|u| u.target.as_deref() == Some("2")),
        "{:?}",
        played.approximated
    );
}
