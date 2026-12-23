//! What a slide may read of the deck, its size and the language of text that states none: a
//! change of either builds the slides that read it again and no other, and the memoized build
//! equals the full build.

use crate::common;

use std::io::{Cursor, Read};

use common::plan_deck::{changed, with_plan};
use typecore_doc::{Changed, Files};
use typeslides_doc::{DeckModel, ENTRY, Memo, build, export_pptx};

/// The module that writes the deck's `Presentation`.
const DECK: &str = "deck.tsx";

/// `files` with `from` replaced by `to` in the deck's module.
fn edit(files: &mut Files, from: &str, to: &str) {
    let text = String::from_utf8(files[DECK].clone()).unwrap();
    assert!(text.contains(from), "{DECK} has no {from:?}");
    files.insert(DECK.into(), text.replacen(from, to, 1).into_bytes());
}

/// Changes `from` to `to` in the deck's module of `files` between two builds of one memo, which
/// builds the plan slide again alone.
fn builds_the_plan_slide_again(files: &mut Files, from: &str, to: &str) {
    let mut memo = Memo::default();
    let before = memo
        .build(files, ENTRY, None, &Changed::All)
        .unwrap_or_else(|e| panic!("{e}"));
    let slides = DeckModel::of(&before).deck.slides.len() as u64;
    edit(files, from, to);
    let after = memo
        .build(files, ENTRY, None, &changed(&[DECK]))
        .unwrap_or_else(|e| panic!("{e}"));
    let full = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    assert!(after == full, "the memoized build is not the full one");
    assert_eq!(memo.work().parts.parts_built, slides + 1);
}

/// The XML of the deck's plan slide.
fn plan_slide(files: &Files) -> String {
    let built = build(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let index = DeckModel::of(&built)
        .deck
        .slides
        .iter()
        .position(|s| s.key.contains("plan"))
        .expect("the plan slide");
    let bytes = export_pptx(files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let mut package = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut part = package
        .by_name(&format!("ppt/slides/slide{}.xml", index + 1))
        .unwrap();
    let mut out = String::new();
    part.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn a_narrations_picture_follows_the_slide_size() {
    let mut files = with_plan(
        "",
        r#"      <SG.Narration src="media/narration/plan.m4a" recorded={4.2} />"#,
    );
    files.insert(
        "media/narration/plan.m4a".into(),
        b"....ftypM4A take".to_vec(),
    );
    files.insert(
        "media/narration/icon.png".into(),
        include_bytes!("../../../testing/decks/quarterly/img/logo.png").to_vec(),
    );
    // An 812800 EMU square 215900 in from the slide's right edge.
    let left_of = |width: i64| format!(r#"<a:off x="{}""#, width - 1_028_700);
    assert!(plan_slide(&files).contains(&left_of(12_192_120)));
    builds_the_plan_slide_again(&mut files, r#"width: "33.867cm""#, r#"width: "25.4cm""#);
    assert!(plan_slide(&files).contains(&left_of(9_144_000)));
}

#[test]
fn the_words_an_effect_plays_by_follow_the_language_of_the_deck() {
    let mut files = with_plan(
        "",
        r#"      <SG.TextBox key="words" frame={{ x: "2cm", y: "12cm", width: "9cm", height: "2cm" }}>売上が増えた</SG.TextBox>
      <SG.Animate>
        <SG.Fade target="words" build="word" />
        <SG.Fade target="words" start="afterPrevious" />
      </SG.Animate>"#,
    );
    let tags = r#"tags={{ owner: "finance" }}"#;
    let speaks = |language: &str| {
        format!(
            r#"{tags} defaultTextStyle={{{{ defPPr: {{ defRPr: {{ lang: "{language}" }} }} }}}}"#
        )
    };
    edit(&mut files, tags, &speaks("en-US"));
    // One word between white space: the group after it begins when one pass ends.
    assert!(plan_slide(&files).contains(r#"<p:cond delay="500"/>"#));
    builds_the_plan_slide_again(&mut files, &speaks("en-US"), &speaks("ja-JP"));
    // Six characters, a word each: five steps of a tenth of the pass more.
    let slide = plan_slide(&files);
    assert!(slide.contains(r#"<p:cond delay="750"/>"#), "{slide}");
}
