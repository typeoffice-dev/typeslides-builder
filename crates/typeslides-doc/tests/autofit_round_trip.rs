//! A deck whose shapes ask the build to fit their text (`autofit`) exports the build's fitted
//! result, not the bare request: the `fontScale` and `lnSpcReduction` a shrinking text takes,
//! the height and the anchor-shifted offset of a shape resizing to its text. PowerPoint opening
//! the export draws what the build drew, and the export imported again states those values,
//! which the build keeps: the second build draws the same slide in the same frames.

use crate::common;

use std::path::Path;
use std::sync::Arc;

use common::app_fonts;
use typecore_doc::Built;
use typecore_doc::Files;
use typecore_font::{AppFonts, CjkPlatform, default_font_mapping};
use typecore_model::schema::a;
use typeslides_doc::{
    DeckModel, ENTRY, build, export_pptx, import_pptx, read_folder, text_resolver,
};
use typeslides_model::schema::p;
use typeslides_render::{RenderOptions, Rendered, SlideDrawing, TextFonts, draw_slide};

/// The quarterly deck with two text boxes on its summary slide asking the build to fit their
/// text: one that shrinks its overflowing words, and one, anchored at its middle, that takes
/// its height from its words (its frame states none).
fn deck() -> Files {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .expect("the quarterly deck reads");
    let path = "slides/summary.tsx";
    let text = String::from_utf8(files[path].clone()).unwrap();
    let boxes = r#"<Title>요약</Title>
      <TextBox key="shrink" name="fit shrink" autofit="shrink"
               frame={{ x: "20cm", y: "12cm", width: "8cm", height: "1.5cm" }}
               shape={{ txBody: { p: [{ r: [{ rPr: { sz: "18pt" }, t: "다음 분기의 매출과 고객과 재고를 모두 한 상자에 적으면 글이 상자를 넘친다" }] }] } }} />
      <TextBox key="grow" name="fit shape" autofit="shape"
               frame={{ x: "2cm", y: "14cm", width: "6cm" }}
               shape={{ txBody: { bodyPr: { anchor: "ctr" }, p: [{ r: [{ rPr: { sz: "18pt" }, t: "Two lines of words in a box six centimetres wide" }] }] } }} />"#;
    assert!(text.contains("<Title>요약</Title>"));
    files.insert(
        path.into(),
        text.replacen("<Title>요약</Title>", boxes, 1).into_bytes(),
    );
    let text = String::from_utf8(files[path].clone()).unwrap();
    files.insert(
        path.into(),
        text.replacen("SlideNumber, Title }", "SlideNumber, TextBox, Title }", 1)
            .into_bytes(),
    );
    files
}

/// The slide holding the shape named `name`, and the shape.
fn named<'a>(built: &'a Built, name: &str) -> (usize, &'a p::Shape) {
    let deck_model = DeckModel::of(built);
    for (i, slide) in deck_model.deck.slides.iter().enumerate() {
        let Some(tree) = slide
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
        else {
            continue;
        };
        for entry in &tree.choice {
            if let p::GroupShapeChoiceChoice::Sp(sp) = entry
                && sp
                    .nv_sp_pr
                    .as_deref()
                    .and_then(|n| n.c_nv_pr.as_deref())
                    .and_then(|c| c.name.as_deref())
                    == Some(name)
            {
                return (i, sp);
            }
        }
    }
    panic!("no shape named {name}")
}

/// What a shape states of its frame and its autofit.
fn fitted(
    sp: &p::Shape,
) -> (
    Option<a::Transform2D>,
    Option<a::TextBodyPropertiesChoiceChoice>,
) {
    (
        sp.sp_pr.as_deref().and_then(|s| s.xfrm.as_deref()).cloned(),
        sp.tx_body
            .as_deref()
            .and_then(|b| b.body_pr.as_deref())
            .and_then(|b| b.choice.clone()),
    )
}

fn drawn(built: &Built, files: &Files, fonts: &Arc<AppFonts>, slide: usize) -> Rendered {
    let deck_model = DeckModel::of(built);
    let resolver = text_resolver(&deck_model.deck, files, fonts).unwrap_or_else(|e| panic!("{e}"));
    let mapping = default_font_mapping();
    let options = RenderOptions {
        text: Some(TextFonts {
            resolver: resolver.as_ref(),
            mapping: &mapping,
            platform: CjkPlatform::MacOs,
        }),
        ..RenderOptions::default()
    };
    match draw_slide(&deck_model.deck, slide, &options).unwrap_or_else(|e| panic!("{e}")) {
        SlideDrawing::Drawn { rendered, .. } => *rendered,
        SlideDrawing::Waiting(_) => panic!("the slide waits for faces"),
    }
}

#[test]
fn an_export_carries_the_fit_and_its_import_draws_the_same_slide() {
    let fonts = app_fonts();
    let files = deck();
    let first = build(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let (slide, shrink) = named(&first, "fit shrink");
    let (_, grow) = named(&first, "fit shape");
    // The build fitted both: a scale under 100 %, and a height from the words.
    let Some(a::TextBodyPropertiesChoiceChoice::NormAutofit(n)) = fitted(shrink).1 else {
        panic!("{:?}", fitted(shrink).1)
    };
    assert!(n.font_scale.is_some_and(|f| f.0 < 100_000), "{n:?}");
    let ext = fitted(grow)
        .0
        .and_then(|x| x.ext.map(|e| e.cy.unwrap().0))
        .unwrap();
    assert!(ext > 0, "the shape took a height from its words");

    let bytes = export_pptx(&files, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    let imported = import_pptx(&bytes).unwrap_or_else(|e| panic!("{e}")).files;
    let second = build(&imported, ENTRY, Some(&fonts)).unwrap_or_else(|e| panic!("{e}"));
    for name in ["fit shrink", "fit shape"] {
        assert_eq!(
            fitted(named(&second, name).1),
            fitted(named(&first, name).1),
            "{name}: the import states what the export carried, and the build keeps it"
        );
    }
    let (second_slide, _) = named(&second, "fit shrink");
    assert_eq!(second_slide, slide);
    // The element keys come from provenance (the TSX source the first build was written
    // from, the imported source the second was), so they are left out; everything drawn is
    // compared.
    let unkeyed = |r: Rendered| -> Vec<String> {
        let text = format!("{:#?}", r.list.items);
        let mut out = Vec::new();
        let mut skip = 0;
        for line in text.lines() {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            if line.trim_start().starts_with("key: Some(") {
                skip = 4;
                continue;
            }
            out.push(line.to_string());
        }
        out
    };
    let before = unkeyed(drawn(&first, &files, &fonts, slide));
    let after = unkeyed(drawn(&second, &imported, &fonts, slide));
    let differing = before.iter().zip(&after).position(|(l, r)| l != r);
    assert!(
        before.len() == after.len() && differing.is_none(),
        "the slide draws the same before and after the round trip: {} vs {} lines, first difference at {differing:?}",
        before.len(),
        after.len()
    );
}
