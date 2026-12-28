//! The memoized layout equals the full layout of the same files, and lays out and draws
//! again only the slides an edit reaches.

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use typecore_doc::Built;
use typecore_doc::Changed;
use typecore_doc::Files;
use typecore_doc::Work;
use typecore_font::AppFonts;
use typecore_model::geometry::{
    ShapeSketch, sketch_stores_nothing, sketched_own_geometry, store_geometry,
};
use typecore_model::schema::a;
use typeslides_doc::{DeckModel, ENTRY, Memo, SlidesWork, build, laid_slide, read_folder};
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_registry::kinds::SLIDE;

/// The quarterly deck with a slide layout whose shapes a `Box` places and three slides
/// laid out by a `Box`: `boxed-a` and `boxed-b` on that layout, each with an equation and a
/// run in a family no face answers, and `boxed-c` on the master's other layout. The plan
/// slide holds the deck's two SmartArt diagrams.
fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    edit(
        &mut files,
        "masters/corporate.tsx",
        "      </Layout>\n",
        r#"      </Layout>
      <Layout id="boxed" name="상자" type="obj">
        <Box display="flex" padding="1cm">
          <Shape key="band" geometry="rect" height="1cm" flexGrow={1} />
        </Box>
      </Layout>
"#,
    );
    edit(
        &mut files,
        "masters/corporate.tsx",
        "import { Layout, Master, Shape, Theme }",
        "import { Box, Layout, Master, Shape, Theme }",
    );
    files.insert("img/mark.png".into(), mark(96));
    for (name, layout, equation) in [
        ("boxed-a", "boxed", true),
        ("boxed-b", "boxed", true),
        ("boxed-c", "title-content", false),
    ] {
        files.insert(
            format!("slides/{name}.tsx"),
            boxed_slide(name, layout, equation),
        );
    }
    edit(
        &mut files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";\n",
        "import Summary from \"./slides/summary\";\nimport BoxedA from \"./slides/boxed-a\";\nimport BoxedB from \"./slides/boxed-b\";\nimport BoxedC from \"./slides/boxed-c\";\n",
    );
    edit(
        &mut files,
        "deck.tsx",
        "      <Summary />\n",
        "      <Summary />\n      <BoxedA />\n      <BoxedB />\n      <BoxedC />\n",
    );
    files
}

fn boxed_slide(key: &str, layout: &str, equation: bool) -> Vec<u8> {
    let equation = if equation {
        r#"
        <Shape key="equation" geometry="rect" width="6cm">
          <TextBody bodyPr={{ wrap: "square" }}>
            <P>
              <AlternateContent>
                <Choice requires="a14">
                  <TextMath>
                    <OMath>
                      <M_R>
                        <MText>{"x+1"}</MText>
                      </M_R>
                    </OMath>
                  </TextMath>
                </Choice>
                <Fallback r={[{ t: "x+1" }]} />
              </AlternateContent>
            </P>
          </TextBody>
        </Shape>"#
    } else {
        r#"
        <Picture key="mark" src="img/mark.png" geometry="rect" width="2cm" />"#
    };
    format!(
        r#"// typecore: imported
import {{ Box, P, Picture, Shape, Slide }} from "@typeslides/components";
import {{ AlternateContent, Choice, Fallback }} from "@typeslides/components/preserved";
import {{ MText, M_R, OMath }} from "@typeslides/components/primitives/math";
import {{ TextBody, TextMath }} from "@typeslides/components/primitives/text";

export default function Boxed() {{
  return (
    <Slide layout="{layout}" key="{key}">
      <Box display="flex" gap="8pt" padding="1cm">
        <Shape key="words" geometry="rect" flexGrow={{1}}
               txBody={{{{ bodyPr: {{ wrap: "square" }}, p: [{{ r: [{{ rPr: {{ latin: {{ typeface: "Nonesuch Display" }}, sz: 2000 }}, t: "{key} 상자 안의 글자" }}] }}] }}}} />{equation}
      </Box>
    </Slide>
  );
}}
"#
    )
    .into_bytes()
}

/// The deck's logo stating `width` pixels in its header, which is all the layout reads of
/// a picture.
fn mark(width: u8) -> Vec<u8> {
    let mut bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly/img/logo.png"),
    )
    .expect("the logo reads");
    bytes[16..20].copy_from_slice(&[0, 0, 0, width]);
    bytes
}

/// `files` with `from` replaced by `to` in `path`, once.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let text = String::from_utf8(files[path].clone()).unwrap();
    assert!(text.contains(from), "{path} has no {from:?}");
    files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
}

fn changed(paths: &[&str]) -> Changed {
    Changed::Files(
        paths
            .iter()
            .map(|p| (*p).to_string())
            .collect::<BTreeSet<_>>(),
    )
}

/// What one memoized build laid out and drew: slides laid out, slide layouts taken,
/// drawings made, drawings taken.
#[derive(Debug, PartialEq, Eq)]
struct Did(u64, u64, u64, u64);

/// Builds `files` through `memo`, checks the build equals the full build of the same files,
/// and answers what the build laid out and drew.
fn step(memo: &mut Memo, files: &Files, fonts: &Arc<AppFonts>, changed: &Changed) -> Did {
    let before = common::counts(memo);
    let kept = memo
        .build(files, ENTRY, Some(fonts), changed)
        .unwrap_or_else(|e| panic!("{e}"));
    let full = build(files, ENTRY, Some(fonts)).unwrap_or_else(|e| panic!("{e}"));
    let full_model = DeckModel::of(&full);
    let kept_model = DeckModel::of(&kept);
    assert!(
        kept_model.layout == full_model.layout,
        "the layouts differ:\n{:#?}\n{:#?}",
        kept_model.layout.substitutions,
        full_model.layout.substitutions
    );
    assert!(kept == full, "the builds differ");
    did(before, common::counts(memo))
}

fn did((a, a_slides): (Work, SlidesWork), (b, b_slides): (Work, SlidesWork)) -> Did {
    Did(
        b.parts.parts_laid_out - a.parts.parts_laid_out,
        b_slides.slides_layout_reused - a_slides.slides_layout_reused,
        b_slides.diagrams_drawn - a_slides.diagrams_drawn,
        b_slides.diagrams_reused - a_slides.diagrams_reused,
    )
}

/// A memo that has built `files` once: every slide laid out and drawn.
fn first(files: &Files, fonts: &Arc<AppFonts>) -> Memo {
    let mut memo = Memo::default();
    assert_eq!(
        step(&mut memo, files, fonts, &Changed::All),
        Did(3, 0, 2, 0)
    );
    memo
}

#[test]
fn the_deck_lays_out_three_slides_and_draws_two_diagrams() {
    let fonts = common::app_fonts();
    let files = deck();
    let built = build(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let deck_model = DeckModel::of(&built);
    // The master's boxed layout, and the three boxed slides.
    assert_eq!(deck_model.layout.parts.len(), 4);
    assert!(
        deck_model
            .layout
            .substitutions
            .iter()
            .any(|s| s.requested == "Nonesuch Display")
    );
    assert!(
        deck_model
            .layout
            .substitutions
            .iter()
            .any(|s| s.requested == "Cambria Math"),
        "{:?}",
        deck_model.layout.substitutions
    );
}

#[test]
fn a_slides_layout_is_answered_with_its_frames_and_none_for_a_slide_with_nothing_laid_out() {
    let fonts = common::app_fonts();
    let built = build(&deck(), ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let slides = &DeckModel::of(&built).deck.slides;
    let mut answered = Vec::new();
    for (index, slide) in slides.iter().enumerate() {
        let Some((plan, laid)) = laid_slide(&built, index) else {
            continue;
        };
        assert!(plan.of(SLIDE, &slide.key), "{}", slide.key);
        assert_eq!(plan.root.key, laid.root);
        assert_eq!(plan.boxes.len(), 1, "{}", slide.key);
        assert!(plan.boxes.keys().all(|key| laid.frames.contains_key(key)));
        answered.push(slide.key.as_str());
    }
    assert_eq!(answered, ["boxed-a", "boxed-b", "boxed-c"]);
    assert!(laid_slide(&built, slides.len()).is_none());
}

#[test]
fn a_kept_slide_whose_lines_moved_says_where_its_box_stands_now() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    let path = "slides/boxed-c.tsx";
    let line = |built: &Built| {
        let slides = &DeckModel::of(built).deck.slides;
        let at = slides.iter().position(|s| s.key == "boxed-c").unwrap();
        let (plan, _) = laid_slide(built, at).unwrap();
        let site = plan.boxes.values().next().unwrap();
        site.source.as_ref().unwrap().line
    };
    let before = line(&build(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}")));
    edit(
        &mut files,
        path,
        "export default",
        "// 상자 하나\nexport default",
    );
    // The step compares the build with a full one, the sites of the boxes with it.
    let did = step(&mut memo, &files, &fonts, &changed(&[path]));
    assert_eq!(did, Did(0, 3, 0, 2));
    let kept = memo
        .build(&files, ENTRY, Some(&fonts), &changed(&[]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(line(&kept), before + 1);
}

#[test]
fn an_edit_to_one_slide_lays_out_that_slide_alone() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    edit(&mut files, "slides/boxed-c.tsx", "상자 안의", "상자 속의");
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/boxed-c.tsx"]));
    assert_eq!(did, Did(1, 2, 0, 2));
    // A slide with no plan lays out nothing and keeps its diagrams' drawings.
    edit(
        &mut files,
        "slides/summary.tsx",
        "요약</Title>",
        "요약 정리</Title>",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/summary.tsx"]));
    assert_eq!(did, Did(0, 3, 0, 2));
    // An edit to one diagram's data draws that diagram again and keeps the other's drawing.
    edit(&mut files, "slides/plan.tsx", "\"출시\"", "\"출시 준비\"");
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/plan.tsx"]));
    assert_eq!(did, Did(0, 3, 1, 1));
    edit(&mut files, "slides/plan.tsx", "\"점검\"", "\"점검과 보고\"");
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/plan.tsx"]));
    assert_eq!(did, Did(0, 3, 1, 1));
    // An edit to the slide around them keeps both drawings.
    edit(
        &mut files,
        "slides/plan.tsx",
        "다음 분기 계획",
        "다음 분기의 계획",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/plan.tsx"]));
    assert_eq!(did, Did(0, 3, 0, 2));
}

#[test]
fn a_family_first_asked_for_by_an_edited_slide_is_still_reported_for_the_slides_after_it() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    // boxed-a asked first for the equations' face and the unanswered family; after the
    // edit only boxed-b, taken from the last build, asks for them.
    files.insert(
        "slides/boxed-a.tsx".into(),
        String::from_utf8(boxed_slide("boxed-a", "boxed", false))
            .unwrap()
            .replace("Nonesuch Display", "Calibri")
            .into_bytes(),
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/boxed-a.tsx"]));
    assert_eq!(did, Did(1, 2, 0, 2));
}

#[test]
fn a_layout_edit_lays_out_the_slides_on_that_layout() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    edit(
        &mut files,
        "masters/corporate.tsx",
        "height=\"1cm\" flexGrow",
        "height=\"2cm\" flexGrow",
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["masters/corporate.tsx"]),
    );
    // boxed-a and boxed-b are on the boxed layout; boxed-c and the plan slide are not.
    assert_eq!(did, Did(2, 1, 0, 2));
}

#[test]
fn a_master_or_theme_edit_lays_out_every_slide_of_that_master() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    edit(&mut files, "masters/corporate.tsx", "\"40pt\"", "\"36pt\"");
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&["masters/corporate.tsx"]),
    );
    assert_eq!(did, Did(3, 0, 2, 0));
    edit(&mut files, "theme.ts", "\"Calibri\"", "\"Arial\"");
    let did = step(&mut memo, &files, &fonts, &changed(&["theme.ts"]));
    assert_eq!(did, Did(3, 0, 2, 0));
}

#[test]
fn a_presentation_or_font_change_lays_out_every_slide_and_a_config_change_what_it_moves() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    edit(
        &mut files,
        "deck.tsx",
        "height: \"19.05cm\"",
        "height: \"19cm\"",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!(did, Did(3, 0, 2, 0));
    files.insert(
        ".typeslides/config.json".into(),
        b"{ \"policy\": { \"maxLines\": 40 } }".to_vec(),
    );
    common::pin(&mut files);
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&[".typeslides/config.json"]),
    );
    // The rules the review checks by are no input of a layout.
    assert_eq!(did, Did(0, 3, 0, 2));
    // A config edit of the versions it pins alone reaches the build through the expansions
    // that read them: no slide calls a component it moves, so every layout is kept.
    let config = String::from_utf8(files[".typeslides/config.json"].clone()).expect("UTF-8");
    files.insert(
        ".typeslides/config.json".into(),
        config
            .replacen("\"library\": {", "\"kits\": {},\n  \"library\": {", 1)
            .into_bytes(),
    );
    let did = step(
        &mut memo,
        &files,
        &fonts,
        &changed(&[".typeslides/config.json"]),
    );
    assert_eq!(did, Did(0, 3, 0, 2));
    // A picture of other proportions under the same path.
    files.insert("img/mark.png".into(), mark(192));
    let did = step(&mut memo, &files, &fonts, &changed(&["img/mark.png"]));
    assert_eq!(did, Did(3, 0, 2, 0));
    // No font files: the text measured by estimate.
    let before = common::counts(&memo);
    let estimated = memo
        .build(&files, ENTRY, None, &changed(&[]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(estimated == build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}")));
    assert_eq!(
        crate::layout_memo::did(before, common::counts(&memo)),
        Did(3, 0, 2, 0)
    );
    // Another app font set: the same faces, read again.
    let other = common::app_fonts();
    assert!(!Arc::ptr_eq(&fonts, &other));
    edit(&mut files, "slides/boxed-c.tsx", "상자 안의", "상자 속의");
    let did = step(&mut memo, &files, &other, &changed(&["slides/boxed-c.tsx"]));
    assert_eq!(did, Did(3, 0, 2, 0));
}

#[test]
fn a_slide_added_removed_or_moved_lays_out_no_slide_it_leaves_as_it_was() {
    let fonts = common::app_fonts();
    let original = deck();
    let mut memo = first(&original, &fonts);
    let slides = original_slides(&original, &fonts) as u64;
    let mut files = original.clone();
    // Added after the motion slide: the boxed slides move by one and keep their layouts.
    add_slide(&mut files, "<Motion />");
    let (did, built) = step_counting(&mut memo, &files, &fonts, &changed(&ADDED));
    assert_eq!((did, built), (Did(0, 3, 0, 2), 1));
    // Removed again: back where they were.
    let (did, built) = step_counting(&mut memo, &original, &fonts, &changed(&ADDED));
    assert_eq!((did, built), (Did(0, 3, 0, 2), 0));
    // boxed-a and boxed-b swap places; boxed-c stays.
    let mut files = original.clone();
    edit(
        &mut files,
        "deck.tsx",
        "      <BoxedA />\n      <BoxedB />\n",
        "      <BoxedB />\n      <BoxedA />\n",
    );
    let (did, built) = step_counting(&mut memo, &files, &fonts, &changed(&ADDED));
    assert_eq!((did, built), (Did(0, 3, 0, 2), 0));
    // Added before the plan slide: it moves and keeps its drawings.
    let mut files = original.clone();
    add_slide(&mut files, "<Plan />");
    let (did, built) = step_counting(&mut memo, &files, &fonts, &changed(&ADDED));
    assert_eq!((did, built), (Did(0, 3, 0, 2), 1));
    // A line added above every slide's call: every slide is taken where it now stands.
    let mut files = original.clone();
    edit(
        &mut files,
        "deck.tsx",
        "import Cover",
        "// The cover.\nimport Cover",
    );
    let before = memo.work();
    let (did, built) = step_counting(&mut memo, &files, &fonts, &changed(&["deck.tsx"]));
    assert_eq!((did, built), (Did(0, 3, 0, 2), 0));
    assert_eq!(
        memo.work().parts.parts_moved - before.parts.parts_moved,
        slides
    );
    // A line added above a boxed slide's elements: its plan keys move, its layout stays.
    edit(
        &mut files,
        "slides/boxed-a.tsx",
        "export default",
        "// Boxed.\nexport default",
    );
    let before = memo.work();
    let (did, built) = step_counting(&mut memo, &files, &fonts, &changed(&["slides/boxed-a.tsx"]));
    assert_eq!((did, built), (Did(0, 3, 0, 2), 0));
    assert_eq!(memo.work().parts.parts_moved - before.parts.parts_moved, 1);
}

/// [`step`], with the slides the registry wrote.
fn step_counting(
    memo: &mut Memo,
    files: &Files,
    fonts: &Arc<AppFonts>,
    changed: &Changed,
) -> (Did, u64) {
    let before = memo.work().parts.parts_built;
    let did = step(memo, files, fonts, changed);
    (did, memo.work().parts.parts_built - before)
}

/// The files adding or removing the extra slide changes.
const ADDED: [&str; 2] = ["deck.tsx", "slides/extra.tsx"];

/// `files` with a slide of its own module added before the element `before` of the deck, on
/// its line.
fn add_slide(files: &mut Files, before: &str) {
    files.insert(
        "slides/extra.tsx".into(),
        br#"import { Slide, Title } from "@typeslides/components";

export default function Extra() {
  return (
    <Slide layout="title-content" key="extra">
      <Title>Extra</Title>
    </Slide>
  );
}
"#
        .to_vec(),
    );
    edit(
        files,
        "deck.tsx",
        "import Summary from \"./slides/summary\";",
        "import Summary from \"./slides/summary\"; import Extra from \"./slides/extra\";",
    );
    edit(files, "deck.tsx", before, &format!("<Extra />{before}"));
}

#[test]
fn a_failed_build_keeps_no_layout() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let mut memo = first(&files, &fonts);
    let good = files.clone();
    // A prop the model refuses: the registry builds and keeps boxed-c, the layout never runs.
    edit(
        &mut files,
        "slides/boxed-c.tsx",
        "gap=\"8pt\"",
        "gap=\"8pt\" bogus=\"x\"",
    );
    let path = ["slides/boxed-c.tsx"];
    assert!(
        memo.build(&files, ENTRY, Some(&fonts), &changed(&path))
            .is_err()
    );
    let did = step(&mut memo, &good, &fonts, &changed(&path));
    assert_eq!(did, Did(3, 0, 2, 0));
}

/// How many times a repeated edit is made.
const K: usize = 20;

#[test]
fn repeating_an_edit_k_times_keeps_the_kept_layouts_flat() {
    let fonts = common::app_fonts();
    let original = deck();
    let mut edited = original.clone();
    edit(&mut edited, "slides/boxed-b.tsx", "상자 안의", "상자 속의");
    let path = ["slides/boxed-b.tsx"];
    let mut memo = first(&original, &fonts);
    let held = memo.held_layouts();
    // Every slide's layout is held, with the plan slide's two drawings.
    assert_eq!(held, (original_slides(&original, &fonts), 2));
    for i in 0..K {
        let files = if i % 2 == 0 { &edited } else { &original };
        let before = common::counts(&memo);
        memo.build(files, ENTRY, Some(&fonts), &changed(&path))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            did(before, common::counts(&memo)),
            Did(1, 2, 0, 2),
            "round {i}"
        );
        assert_eq!(memo.held_layouts(), held, "round {i}");
    }
    let last = if K.is_multiple_of(2) {
        &original
    } else {
        &edited
    };
    assert!(memo.kept().unwrap() == &build(last, ENTRY, Some(&fonts)).unwrap());
}

fn original_slides(files: &Files, fonts: &Arc<AppFonts>) -> usize {
    DeckModel::of(&build(files, ENTRY, Some(fonts)).unwrap())
        .deck
        .slides
        .len()
}

/// A slide whose free shape asks the build to fit its text (`autofit`) is laid out by itself
/// and taken from the build before when an edit reaches another slide; the memoized build
/// equals the full one throughout, and the free box the edit lengthens shrinks.
#[test]
fn an_edit_fits_the_requested_shapes_of_the_slide_it_reaches_alone() {
    let fonts = common::app_fonts();
    let mut files = deck();
    let free = |words: &str| {
        format!(
            r#"<Title>요약</Title>
      <Shape key="fit" geometry="rect" autofit="shrink"
             frame={{{{ x: "20cm", y: "12cm", width: "8cm", height: "1.5cm" }}}}
             txBody={{{{ p: [{{ r: [{{ rPr: {{ sz: "18pt" }}, t: "{words}" }}] }}] }}}} />"#
        )
    };
    edit(
        &mut files,
        "slides/summary.tsx",
        "<Title>요약</Title>",
        &free("짧은 글"),
    );
    let mut memo = Memo::default();
    // The three boxed slides and the summary, whose request gives it a plan.
    assert_eq!(
        step(&mut memo, &files, &fonts, &Changed::All),
        Did(4, 0, 2, 0)
    );
    edit(&mut files, "slides/boxed-c.tsx", "상자 안의", "상자 속의");
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/boxed-c.tsx"]));
    assert_eq!(did, Did(1, 3, 0, 2));

    let long = "다음 분기의 매출과 고객과 재고를 모두 한 상자에 적으면 글이 상자를 넘쳐 줄어든다";
    edit(&mut files, "slides/summary.tsx", "짧은 글", long);
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/summary.tsx"]));
    assert_eq!(did, Did(1, 3, 0, 2));
    let built = build(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let deck_model = DeckModel::of(&built);
    let scaled = deck_model.deck.slides.iter().any(|s| {
        s.slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
            .is_some_and(|t| {
                t.choice.iter().any(|e| {
                    let p::GroupShapeChoiceChoice::Sp(sp) = e else {
                        return false;
                    };
                    matches!(
                        sp.tx_body
                            .as_deref()
                            .and_then(|b| b.body_pr.as_deref())
                            .and_then(|b| b.choice.as_ref()),
                        Some(a::TextBodyPropertiesChoiceChoice::NormAutofit(n))
                            if n.font_scale.is_some_and(|f| f.0 < 100_000)
                    )
                })
            })
    });
    assert!(scaled, "the lengthened free box shrinks");
}

/// [`deck`] with a sketched shape wherever a build can size one: two `Box` leaves of the
/// master's boxed layout (one the layout leaves no width), a shape and a picture of `boxed-c`, a free shape stating its frame on the summary slide (which
/// has no plan), and on the cover a shape fitted to its text (`autofit="shape"`, no height) and
/// a placeholder taking its frame and its geometry from its slide layout and master, and a text
/// box stating a height its words then set.
fn sketched_deck() -> Files {
    let mut files = deck();
    edit(
        &mut files,
        "masters/corporate.tsx",
        r#"<Shape key="band" geometry="rect" height="1cm" flexGrow={1} />"#,
        r#"<Shape key="band" geometry="rect" height="1cm" flexGrow={1} line={{ sketch: "scribble" }} />
          <Shape key="mark" geometry="ellipse" width="3cm" height="1cm" line={{ sketch: "curved" }} />"#,
    );
    edit(
        &mut files,
        "slides/boxed-c.tsx",
        r#"<Picture key="mark""#,
        r#"<Shape key="sketched" geometry="ellipse" width="3cm" line={{ width: "2pt", sketch: "freehand" }} />
        <Picture key="mark""#,
    );
    edit(
        &mut files,
        "slides/boxed-c.tsx",
        r#"geometry="rect" width="2cm" />"#,
        r#"geometry="rect" width="2cm" line={{ sketch: "scribble" }} />"#,
    );
    // The master's body is a rounded rectangle, which the cover's sketched body inherits.
    edit(
        &mut files,
        "masters/corporate.tsx",
        "placeholder={{ type: \"body\", idx: 1 }}\n             frame=",
        "placeholder={{ type: \"body\", idx: 1 }} geometry=\"roundRect\"\n             frame=",
    );
    edit(
        &mut files,
        "slides/summary.tsx",
        "<Title>요약</Title>",
        r#"<Title>요약</Title>
      <Shape key="free" geometry="triangle" frame={{ x: "20cm", y: "12cm", width: "8cm", height: "4cm" }}
             line={{ sketch: { style: "scribble", seed: 5 } }} />"#,
    );
    edit(
        &mut files,
        "slides/cover.tsx",
        "<Title>SlideGlance 2 분기 보고</Title>",
        r#"<Title>SlideGlance 2 분기 보고</Title>
      <Shape key="fit" geometry="roundRect" autofit="shape" frame={{ x: "2cm", y: "12cm", width: "8cm" }}
             line={{ sketch: "curved" }} txBody={{ p: [{ r: [{ t: "짧은 글" }] }] }} />
      <Shape key="body" placeholder={{ type: "body", idx: 1 }} line={{ sketch: "curved" }} />
      <TextBox key="note" autofit="shape" frame={{ x: "12cm", y: "12cm", width: "8cm", height: "3cm" }}
               line={{ sketch: "freehand" }}>상자 글</TextBox>"#,
    );
    edit(
        &mut files,
        "slides/cover.tsx",
        "import { Slide, Title }",
        "import { Shape, Slide, TextBox, Title }",
    );
    files
}

/// Every sketched shape of every part of `built` is written with the sketched path of its
/// stored geometry at the frame it states or takes from its slide layout (the stored geometry
/// itself at a frame with no width or no height), and no custom geometry is left awaiting its
/// path. Answers how many sketched shapes there are, and how many of them hold a sketched path.
fn sketched_paths_follow_their_frames(built: &Built) -> (usize, usize) {
    fn walk(scope: &Scope<'_>, tree: &p::GroupShape, checked: &mut (usize, usize)) {
        for entry in &tree.choice {
            let (sp_pr, placed) = match entry {
                p::GroupShapeChoiceChoice::Sp(sp) => (sp.sp_pr.as_deref(), Placed::Shape(sp)),
                p::GroupShapeChoiceChoice::Pic(pic) => (pic.sp_pr.as_deref(), Placed::Picture(pic)),
                p::GroupShapeChoiceChoice::GrpSp(g) => {
                    walk(scope, g, checked);
                    continue;
                }
                _ => continue,
            };
            let Some(sp_pr) = sp_pr else {
                continue;
            };
            if let Some(a::ShapePropertiesChoiceChoice::CustGeom(g)) = &sp_pr.choice {
                assert!(
                    g.path_lst.as_deref().is_some_and(|l| !l.path.is_empty()),
                    "a custom geometry awaits its path"
                );
            }
            if ShapeSketch::of(sp_pr).is_none() {
                continue;
            }
            let ext = scope
                .transform(placed)
                .and_then(|x| x.value.ext.clone())
                .expect("a sketched shape's size");
            let (w, h) = (ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0));
            // A placeholder stating no geometry keeps a sketch storing none and holds the path
            // of the geometry it inherits, as PowerPoint 16.114 writes it.
            if sketch_stores_nothing(sp_pr) {
                assert!(
                    matches!(
                        sp_pr.choice,
                        Some(a::ShapePropertiesChoiceChoice::CustGeom(_))
                    ),
                    "a sketched placeholder stating no geometry holds its path"
                );
            } else {
                assert!(
                    sp_pr.choice == sketched_own_geometry(sp_pr, w, h),
                    "the geometry of a sketched shape {w} by {h} EMU"
                );
            }
            checked.0 += 1;
            if matches!(
                sp_pr.choice,
                Some(a::ShapePropertiesChoiceChoice::CustGeom(_))
            ) {
                checked.1 += 1;
            }
        }
    }
    let deck = &DeckModel::of(built).deck;
    let tree = |c: Option<&p::CommonSlideData>| c.and_then(|c| c.sp_tree.as_deref()).cloned();
    let mut checked = (0, 0);
    for (m, master) in deck.masters.iter().enumerate() {
        let scope = Scope::master(deck, m).unwrap();
        if let Some(t) = tree(master.master.c_sld.as_deref()) {
            walk(&scope, &t, &mut checked);
        }
        for (l, layout) in master.layouts.iter().enumerate() {
            let scope = Scope::layout(deck, m, l).unwrap();
            if let Some(t) = tree(layout.layout.c_sld.as_deref()) {
                walk(&scope, &t, &mut checked);
            }
        }
    }
    for (s, slide) in deck.slides.iter().enumerate() {
        let scope = Scope::slide(deck, s).unwrap();
        if let Some(t) = tree(slide.slide.c_sld.as_deref()) {
            walk(&scope, &t, &mut checked);
        }
    }
    checked
}

/// The names of the geometries the sketched shapes of the slide keyed `slide` store.
fn stored_on(built: &Built, slide: &str) -> Vec<String> {
    let slide = DeckModel::of(built)
        .deck
        .slides
        .iter()
        .find(|s| s.key == slide)
        .unwrap_or_else(|| panic!("no slide {slide}"));
    let tree = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
        .expect("a shape tree");
    tree.choice
        .iter()
        .filter_map(|entry| match entry {
            p::GroupShapeChoiceChoice::Sp(sp) => sp.sp_pr.as_deref(),
            _ => None,
        })
        .filter_map(ShapeSketch::of)
        .filter_map(|sketch| sketch.stored.map(|(definition, _)| definition.name))
        .collect()
}

/// The cover's sketched body placeholder, stating no geometry, keeps a sketch storing none and
/// holds the path generated from the rounded rectangle it inherits from the master, as
/// PowerPoint 16.114 writes a sketched placeholder (`sketched-outlines`, `sk-ph`).
fn placeholder_holds_the_inherited_path(built: &Built) {
    let (index, slide) = DeckModel::of(built)
        .deck
        .slides
        .iter()
        .enumerate()
        .find(|(_, s)| s.key == "cover")
        .expect("the cover");
    let deck_model = DeckModel::of(built);
    let scope = Scope::slide(&deck_model.deck, index).expect("the cover's scope");
    let tree = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
        .expect("a shape tree");
    let (body, shape) = tree
        .choice
        .iter()
        .find_map(|entry| match entry {
            p::GroupShapeChoiceChoice::Sp(sp)
                if sp
                    .nv_sp_pr
                    .as_deref()
                    .and_then(|nv| nv.nv_pr.as_deref())
                    .is_some_and(|nv| nv.ph.is_some()) =>
            {
                sp.sp_pr
                    .as_deref()
                    .filter(|s| ShapeSketch::of(s).is_some())
                    .map(|s| (s, sp))
            }
            _ => None,
        })
        .expect("the sketched placeholder");
    assert!(
        sketch_stores_nothing(body),
        "the placeholder's sketch stores nothing"
    );
    let ext = scope
        .transform(Placed::Shape(shape))
        .and_then(|x| x.value.ext.clone())
        .expect("the placeholder's size");
    let stored = store_geometry(
        body,
        &a::ShapePropertiesChoiceChoice::PrstGeom(Box::new(a::PresetGeometry2D {
            prst: Some(a::ShapeType::RoundRect),
            av_lst: Some(Box::default()),
            unknown: Default::default(),
        })),
    );
    let generated = sketched_own_geometry(
        &stored,
        ext.cx.map_or(0, |v| v.0),
        ext.cy.map_or(0, |v| v.0),
    );
    assert_eq!(body.choice, generated);
}

/// The sizes of the sketched shapes of the slide keyed `slide`, as written.
fn sketched_on(built: &Built, slide: &str) -> Vec<(i64, i64)> {
    let slide = DeckModel::of(built)
        .deck
        .slides
        .iter()
        .find(|s| s.key == slide)
        .unwrap_or_else(|| panic!("no slide {slide}"));
    let tree = slide
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref())
        .expect("a shape tree");
    let mut out = Vec::new();
    let mut stack = vec![tree];
    while let Some(t) = stack.pop() {
        for entry in &t.choice {
            match entry {
                p::GroupShapeChoiceChoice::Sp(sp) => {
                    let Some(sp_pr) = sp.sp_pr.as_deref() else {
                        continue;
                    };
                    if ShapeSketch::of(sp_pr).is_none() {
                        continue;
                    }
                    if let Some(ext) = sp_pr.xfrm.as_deref().and_then(|x| x.ext.as_deref()) {
                        out.push((ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0)));
                    }
                }
                p::GroupShapeChoiceChoice::GrpSp(g) => stack.push(g),
                _ => {}
            }
        }
    }
    out
}

/// A sketched shape is written with the path of the size each build leaves it, through the
/// memoized build as through the full one: resizing a free shape, a `Box` leaf or a shape fitted
/// to its text writes the path of the new size, an edit elsewhere keeps the sketched slides as
/// they were, and a free shape that states its frame adds no plan to its slide.
#[test]
fn a_sketched_shape_takes_the_path_of_the_size_each_build_leaves_it() {
    let fonts = common::app_fonts();
    let mut files = sketched_deck();
    let mut memo = Memo::default();
    // The three boxed slides and the cover, whose fitted and inherited sketches give it a
    // plan; the summary's free shape gives it none. Every sketched shape holds its path but the
    // layout's band, which the layout leaves no width and which holds its rectangle; the
    // cover's body stores the rounded rectangle it inherits from the master.
    assert_eq!(
        step(&mut memo, &files, &fonts, &Changed::All),
        Did(4, 0, 2, 0)
    );
    assert_eq!(
        sketched_paths_follow_their_frames(memo.kept().unwrap()),
        (8, 7)
    );
    assert!(stored_on(memo.kept().unwrap(), "cover").contains(&"roundRect".to_owned()));
    placeholder_holds_the_inherited_path(memo.kept().unwrap());

    // The free shape resized: its slide has no plan to lay out, and its path follows.
    edit(
        &mut files,
        "slides/summary.tsx",
        "width: \"8cm\", height: \"4cm\"",
        "width: \"10cm\", height: \"4cm\"",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/summary.tsx"]));
    assert_eq!(did, Did(0, 4, 0, 2));
    assert_eq!(
        sketched_on(memo.kept().unwrap(), "summary"),
        [(3_600_000, 1_440_000)]
    );
    assert_eq!(
        sketched_paths_follow_their_frames(memo.kept().unwrap()),
        (8, 7)
    );

    // The Box leaf resized by its box's padding.
    let before = sketched_on(memo.kept().unwrap(), "boxed-c");
    edit(
        &mut files,
        "slides/boxed-c.tsx",
        "padding=\"1cm\"",
        "padding=\"2cm\"",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/boxed-c.tsx"]));
    assert_eq!(did, Did(1, 3, 0, 2));
    let after = sketched_on(memo.kept().unwrap(), "boxed-c");
    assert_ne!(before, after, "the leaf takes another size");
    assert_eq!(
        sketched_paths_follow_their_frames(memo.kept().unwrap()),
        (8, 7)
    );

    // The fitted shape's text lengthened: it grows, and its path with it.
    let before = sketched_on(memo.kept().unwrap(), "cover");
    edit(
        &mut files,
        "slides/cover.tsx",
        "짧은 글",
        "다음 분기의 매출과 고객과 재고를 모두 한 상자에 적으면 상자가 글에 맞춰 길어진다",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/cover.tsx"]));
    assert_eq!(did, Did(1, 3, 0, 2));
    assert_ne!(before, sketched_on(memo.kept().unwrap(), "cover"));
    assert_eq!(
        sketched_paths_follow_their_frames(memo.kept().unwrap()),
        (8, 7)
    );

    // The text box's words lengthened: the layout fits it to them and writes its path at the
    // fitted size, the one path of it this build generates (the registry leaves it awaiting
    // the fit: `a_fitted_sketched_text_box_takes_its_path_once_after_the_fit`).
    let before = sketched_on(memo.kept().unwrap(), "cover");
    edit(
        &mut files,
        "slides/cover.tsx",
        "상자 글",
        "글이 길어지면 글 상자도 함께 길어지고 스케치 경로도 새 크기로 다시 만든다",
    );
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/cover.tsx"]));
    assert_eq!(did, Did(1, 3, 0, 2));
    assert_ne!(before, sketched_on(memo.kept().unwrap(), "cover"));
    assert_eq!(
        sketched_paths_follow_their_frames(memo.kept().unwrap()),
        (8, 7)
    );

    // An edit to another slide keeps every sketched slide as it was, the very slide.
    let kept = |memo: &Memo, key: &str| {
        Arc::clone(
            DeckModel::of(memo.kept().unwrap())
                .deck
                .slides
                .iter()
                .find(|s| s.key == key)
                .unwrap(),
        )
    };
    let held: Vec<_> = ["summary", "boxed-c", "cover"]
        .iter()
        .map(|k| kept(&memo, k))
        .collect();
    edit(&mut files, "slides/boxed-a.tsx", "상자 안의", "상자 속의");
    let did = step(&mut memo, &files, &fonts, &changed(&["slides/boxed-a.tsx"]));
    assert_eq!(did, Did(1, 3, 0, 2));
    for (key, was) in ["summary", "boxed-c", "cover"].iter().zip(&held) {
        assert!(Arc::ptr_eq(was, &kept(&memo, key)), "{key} is built again");
    }

    // A slide added before the cover moves every sketched slide, which keeps its paths.
    add_slide(&mut files, "<Cover />");
    step(&mut memo, &files, &fonts, &changed(&ADDED));
    assert_eq!(
        sketched_paths_follow_their_frames(memo.kept().unwrap()),
        (8, 7)
    );
}
