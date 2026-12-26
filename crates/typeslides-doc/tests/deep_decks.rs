//! A deck whose elements stand as deep inside one another as a part may hold them is imported,
//! built, written and drawn on the smallest stack a deck is opened on, that of the wasm build.

use crate::common;

use std::path::Path;
use std::thread;

use typecore_ooxml::MAX_NESTED;
use typeslides_doc::{
    DeckModel, ENTRY, ImportForm, ImportOptions, build, export_pptx, import_pptx_with_options,
};
use typeslides_render::{RenderOptions, SlideDrawing, draw_slide};

use common::rewrite_slides;

/// The stack of the wasm build, or what stands for it in a build without optimisation, whose
/// frames take up to five times the bytes: these decks open in the release web viewer on 1 MiB,
/// and take 1 to 5 MiB without optimisation.
const SMALLEST: usize = if cfg!(debug_assertions) {
    6 << 20
} else {
    1 << 20
};

const NAMESPACES: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main""#;

/// The start of a group, its identifier left to fill in.
const GROUP: &str = r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="ID" name="G"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="900000" cy="900000"/><a:chOff x="0" y="0"/><a:chExt cx="900000" cy="900000"/></a:xfrm></p:grpSpPr>"#;

/// A filled rectangle with `body` as its text body.
fn shape(body: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="5" name="S"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="900000" cy="900000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="CC3300"/></a:solidFill></p:spPr>{body}</p:sp>"#
    )
}

/// `inside` in `levels` groups, each started by `open` and ended by `close`.
fn grouped(open: &str, close: &str, levels: usize, inside: &str) -> String {
    let opened: String = (0..levels)
        .map(|i| open.replace("ID", &(i + 10).to_string()))
        .collect();
    format!("{opened}{inside}{}", close.repeat(levels))
}

/// A deck of one repository deck whose slides hold `tree` in their shape tree and `rest` after it.
fn deck(tree: &str, rest: &str) -> Vec<u8> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/corpus/decks/python-pptx/test_slides.pptx");
    let slide = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:sld {NAMESPACES}><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{tree}</p:spTree></p:cSld>{rest}</p:sld>"#
    );
    rewrite_slides(&std::fs::read(source).expect("the deck"), |_| slide.clone())
}

/// Opens `bytes` as the viewer does, writes it as a package again and draws its first slide, all
/// on the smallest stack; what stopped it, or how many items the slide drew.
fn opened(bytes: Vec<u8>) -> Result<usize, String> {
    thread::Builder::new()
        .stack_size(SMALLEST)
        .spawn(move || {
            let options = ImportOptions {
                form: ImportForm::Literal,
                ..ImportOptions::default()
            };
            let files = import_pptx_with_options(&bytes, &options)
                .map_err(|e| format!("import: {e}"))?
                .files;
            let built = build(&files, ENTRY, None).map_err(|e| format!("build: {e}"))?;
            let deck = DeckModel::of(&built);
            let drawn = draw_slide(&deck.deck, 0, &RenderOptions::default())
                .map_err(|e| format!("draw: {e}"))?;
            export_pptx(&files, ENTRY, None).map_err(|e| format!("export: {e}"))?;
            match drawn {
                SlideDrawing::Drawn { rendered, .. } => Ok(rendered.list.items.len()),
                SlideDrawing::Waiting(_) => Err("the slide waits for faces".into()),
            }
        })
        .expect("a thread")
        .join()
        .expect("the deck is opened without a panic")
}

#[test]
fn groups_nested_to_the_bound_open_and_draw_on_the_smallest_stack() {
    // The shape tree is a group itself.
    let groups = grouped(GROUP, "</p:grpSp>", MAX_NESTED - 1, &shape(""));
    assert!(opened(deck(&groups, "")).expect("opens") > 0);
}

#[test]
fn groups_nested_in_alternate_content_open_and_draw_on_the_smallest_stack() {
    let open = format!("<mc:AlternateContent><mc:Fallback>{GROUP}");
    let close = "</p:grpSp></mc:Fallback></mc:AlternateContent>";
    let groups = grouped(&open, close, MAX_NESTED - 1, &shape(""));
    assert!(opened(deck(&groups, "")).expect("opens") > 0);
}

#[test]
fn an_equation_nested_to_the_bound_in_groups_nested_to_the_bound_opens_and_draws() {
    let run = "<m:r><m:t>x</m:t></m:r>";
    let fractions = format!(
        "{}{run}{}",
        format!("<m:f><m:num>{run}</m:num><m:den>").repeat(MAX_NESTED - 2),
        "</m:den></m:f>".repeat(MAX_NESTED - 2),
    );
    let body = format!(
        r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><mc:AlternateContent><mc:Choice Requires="a14"><a14:m><m:oMathPara><m:oMath>{fractions}</m:oMath></m:oMathPara></a14:m></mc:Choice><mc:Fallback/></mc:AlternateContent></a:p></p:txBody>"#
    );
    let groups = grouped(GROUP, "</p:grpSp>", MAX_NESTED - 1, &shape(&body));
    assert!(opened(deck(&groups, "")).expect("opens") > 0);
}

#[test]
fn time_nodes_nested_to_the_bound_open_on_the_smallest_stack() {
    let levels = MAX_NESTED - 2;
    let opens: String = (1..=levels)
        .map(|i| format!(r#"<p:par><p:cTn id="{i}" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst>"#))
        .collect();
    let set = format!(
        r#"<p:set><p:cBhvr><p:cTn id="{}" dur="1" fill="hold"/><p:tgtEl><p:spTgt spid="5"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>"#,
        levels + 1
    );
    let timing = format!(
        "<p:timing><p:tnLst>{opens}{set}{}</p:tnLst></p:timing>",
        "</p:childTnLst></p:cTn></p:par>".repeat(levels)
    );
    assert!(opened(deck(&shape(""), &timing)).expect("opens") > 0);
}

#[test]
fn elements_kept_as_written_to_the_greatest_depth_open_on_the_smallest_stack() {
    let levels = typecore_ooxml::MAX_DEPTH - 6;
    let kept = format!(
        r#"{}<p:extLst><p:ext uri="{{X}}">{}{}</p:ext></p:extLst>"#,
        shape(""),
        r#"<x:a xmlns:x="urn:x">"#.repeat(levels),
        "</x:a>".repeat(levels)
    );
    assert!(opened(deck(&kept, "")).expect("opens") > 0);
}

#[test]
fn a_slide_nested_past_the_bound_never_ends_the_program() {
    for levels in [MAX_NESTED, 2_000] {
        let groups = grouped(GROUP, "</p:grpSp>", levels, &shape(""));
        let refused = opened(deck(&groups, "")).expect_err("the slide does not read");
        assert!(refused.starts_with("import: "), "{refused}");
    }
}
