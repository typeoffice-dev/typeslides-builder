//! The layout of named slides (`typeslides layout --slide`) is each slide's layout in the whole deck's
//! report, whether the slides alone are measured or, where a kept review finding needs every
//! slide, all of them; and the incremental path answers the same after an edit.

use crate::common;

use std::path::Path;
use std::sync::Arc;
use typeslides_lang::SlidesQueryError;

use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_lang::Wants;
use typeslides_doc::{ENTRY, read_folder};
use typeslides_lang::{Analyser, LayoutReport, analyse, layout_of_slides};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

const LAYOUT: Wants = Wants {
    layout: true,
    context: false,
};

/// Asserts that the report of `keys` holds, for each, the slide report of `whole`, and the
/// masters, layouts and fonts of the deck.
fn assert_slides_of(whole: &LayoutReport, alone: &LayoutReport, keys: &[&str]) {
    let expected: Vec<_> = whole
        .slides
        .iter()
        .filter(|s| keys.contains(&s.key.as_str()))
        .collect();
    assert_eq!(expected.len(), keys.len(), "every key names a slide");
    assert_eq!(alone.slides.iter().collect::<Vec<_>>(), expected);
    assert_eq!(
        alone.selected,
        expected.iter().map(|s| s.key.clone()).collect::<Vec<_>>()
    );
    assert_eq!(alone.unit, whole.unit);
    assert_eq!(alone.measured, whole.measured);
    assert_eq!(alone.parts, whole.parts);
    assert_eq!(alone.unread_fonts, whole.unread_fonts);
    assert_eq!(alone.substitutions, whole.substitutions);
    assert_eq!(alone.installed, whole.installed);
    assert!(alone.runs.is_empty());
}

fn whole(files: &Files, fonts: &Arc<AppFonts>) -> LayoutReport {
    analyse(files, ENTRY, Some(fonts), LAYOUT)
        .layout
        .expect("the deck builds")
}

#[test]
fn a_slides_layout_alone_is_its_layout_in_the_whole_deck() {
    let fonts = common::app_fonts();
    let files = quarterly();
    let whole = whole(&files, &fonts);
    for slide in &whole.slides {
        let keys = [slide.key.clone()];
        let alone = layout_of_slides(&files, ENTRY, Some(&fonts), &keys).expect("the slide");
        assert_slides_of(&whole, &alone, &[slide.key.as_str()]);
        assert_eq!(alone.composition, slide.composition);
    }
    // Two slides, named out of deck order, come in deck order.
    let keys = ["summary".to_string(), "cover".to_string()];
    let alone = layout_of_slides(&files, ENTRY, Some(&fonts), &keys).expect("the slides");
    assert_slides_of(&whole, &alone, &["cover", "summary"]);
}

#[test]
fn a_kept_finding_judged_across_slides_marks_a_slide_read_with_the_others() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    // The cover's title is the plan's, which the plan is found for across the two slides,
    // and the config keeps that finding at the plan's module.
    let cover = "slides/cover.tsx";
    let text = String::from_utf8(files[cover].clone()).unwrap();
    files.insert(
        cover.into(),
        text.replacen("SlideGlance 2 분기 보고", "다음 분기 계획", 1)
            .into_bytes(),
    );
    let config = ".typeslides/config.json";
    let mut json: serde_json::Value = serde_json::from_slice(&files[config]).unwrap();
    json["review"] = serde_json::json!({
        "kept": [{
            "code": "slide-title-duplicate",
            "file": "slides/plan.tsx",
            "reason": "the cover names the plan it opens"
        }]
    });
    files.insert(config.into(), serde_json::to_vec(&json).unwrap());
    let whole = whole(&files, &fonts);
    let plan = whole.slides.iter().find(|s| s.key == "plan").unwrap();
    assert!(
        plan.elements
            .iter()
            .any(|e| e.render_reasons.iter().any(|r| r == "kept-warning")),
        "the kept finding marks the plan's title: {:?}",
        plan.elements
    );
    let keys = ["plan".to_string()];
    let alone = layout_of_slides(&files, ENTRY, Some(&fonts), &keys).expect("the slide");
    assert_slides_of(&whole, &alone, &["plan"]);
}

#[test]
fn a_key_no_slide_has_is_an_error_naming_the_slides() {
    let files = quarterly();
    let keys = ["cover".to_string(), "closing".to_string()];
    let err = layout_of_slides(&files, ENTRY, None, &keys).expect_err("closing is no slide's key");
    let Some(SlidesQueryError::UnknownSlide { key, slides }) = err.product_error() else {
        panic!("closing is no slide's key: {err:?}");
    };
    assert_eq!(key, "closing");
    assert!(slides.contains(&"cover".to_string()));
}

#[test]
fn the_incremental_path_answers_a_slide_after_an_edit_as_a_fresh_reading_does() {
    let fonts = common::app_fonts();
    let mut files = quarterly();
    let mut analyser = Analyser::default();
    analyser.analyse(&Changed::All, &files, ENTRY, Some(&fonts), LAYOUT);
    let measured = analyser.slides_measured();
    let plan = "slides/plan.tsx";
    let text = String::from_utf8(files[plan].clone()).unwrap();
    files.insert(
        plan.into(),
        text.replacen("다음 분기 계획", "다음 분기 계획과 일정", 1)
            .into_bytes(),
    );
    let changed = Changed::Files([plan.to_string()].into());
    let keys = ["plan".to_string()];
    let memoized = analyser
        .analyse(&changed, &files, ENTRY, Some(&fonts), LAYOUT)
        .layout
        .expect("the deck builds")
        .of_slides(&keys)
        .expect("the slide");
    assert_eq!(
        analyser.slides_measured() - measured,
        1,
        "the edited slide alone is measured again"
    );
    let fresh = layout_of_slides(&files, ENTRY, Some(&fonts), &keys).expect("the slide");
    assert_eq!(memoized, fresh);
}
