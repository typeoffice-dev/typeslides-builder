//! Where the deck draws a call (`docs/design/component-model.md`, live editing path), and a
//! design of its component drawn in that place: a preview of the design the call has draws
//! what the deck draws of it.

use std::collections::BTreeMap;

use crate::common::app_fonts;
use crate::previews::{shapes, slide_xml, without};
use crate::swap_edits::{SUMMARY, deck_with_components, path_of, replaced, tree};
use typecore_doc::{Built, Files};
use typecore_lang::ast::node_at;
use typecore_registry::Node;
use typeslides_doc::{DeckModel, ENTRY, build};
use typeslides_lang::{
    Frame, PreviewCache, PreviewRequest, PreviewSource, SampleDeck, call_frame, design_preview,
    preview_frame,
};
use typeslides_registry::Registry;

/// The deck with calls in a row on its summary slide: one of a library design drawn as a box,
/// one of a library tree design, and two of designs of the deck whose functions read nothing of
/// their call's place.
fn laid_out() -> Files {
    let files = replaced(
        deck_with_components(),
        SUMMARY,
        "      <DateTime key=\"date\" />",
        concat!(
            "      <Box key=\"row\" position=\"absolute\" inset=\"14cm auto auto 1cm\" width=\"26cm\" height=\"4cm\" gap=\"0.5cm\" padding=\"0.2cm\">\n",
            "        <KpiTile key=\"held\" flexGrow={1} margin=\"0.1cm\" label=\"재고\" value=\"7\" />\n",
            "        <NumberBadge key=\"badge\" design=\"ring\" alignSelf=\"center\" number={3} />\n",
            "        <Card key=\"inner\" title=\"Cost\" />\n",
            "        <KpiTile key=\"boxed\" design=\"boxed\" label=\"주문\" value=\"40\" />\n",
            "      </Box>\n",
            "      <DateTime key=\"date\" />"
        ),
    );
    replaced(
        files,
        SUMMARY,
        "import { BulletList,",
        "import { Box, NumberBadge, BulletList,",
    )
}

/// The shapes of a slide's XML without their names, which a build numbers by the slide's other
/// shapes.
pub fn nameless(xml: &str) -> Vec<String> {
    shapes(xml).iter().map(|s| without(s, "name")).collect()
}

/// The place of the summary slide in `built`.
pub fn summary(built: &Built) -> usize {
    let slides = &DeckModel::of(built).deck.slides;
    slides
        .iter()
        .position(|s| s.key == "summary")
        .expect("the summary slide")
}

/// The shapes a preview of the call `element` of `component` through `design` draws at `frame`,
/// where its block stands, and the slide's XML.
pub fn drawn_at(
    files: &Files,
    root: &Node,
    (component, element, design): (&str, &str, &str),
    frame: Option<Frame>,
) -> (Vec<String>, Option<Frame>, String) {
    let fonts = app_fonts();
    let source = PreviewSource::Element {
        element: element.to_string(),
        frame,
    };
    let preview = design_preview(
        Registry::shared(),
        &SampleDeck {
            files,
            tree: root,
            fonts: Some(&fonts),
        },
        &PreviewRequest {
            source: &source,
            component,
            design,
            settings: &BTreeMap::new(),
            layout: None,
        },
        &mut PreviewCache::new(),
        &mut |built| (slide_xml(built, 0), preview_frame(built)),
    )
    .expect("the preview draws");
    let (xml, stands) = preview.drawn;
    (nameless(&xml), stands, xml)
}

#[test]
fn a_call_in_a_layout_is_drawn_alone_where_and_as_the_deck_draws_it() {
    let files = laid_out();
    let built = build(&files, ENTRY, Some(&app_fonts())).expect("the deck builds");
    let root = tree(&files);
    let slide = summary(&built);
    let deck = nameless(&slide_xml(&built, slide));
    let mut before = Frame::default();
    for (component, key, design) in [
        ("KpiTile", "held", "basic"),
        ("NumberBadge", "badge", "ring"),
        ("Card", "inner", "basic"),
        ("KpiTile", "boxed", "boxed"),
    ] {
        let path = path_of(&root, component, key);
        let call = node_at(&root, &path).expect("the call");
        let frame = call_frame(&built, slide, &root, &call.path)
            .unwrap_or_else(|| panic!("the layout places {key}"));
        assert!(
            frame.cx > 0 && frame.cy > 0 && frame.x >= before.x + before.cx,
            "{key} at {frame:?} stands beside {before:?}"
        );
        let (shown, stands, _) = drawn_at(&files, &root, (component, &path, design), Some(frame));
        assert_eq!(stands, Some(frame), "{key}");
        assert!(!shown.is_empty(), "{key} draws nothing");
        for shape in &shown {
            assert!(
                deck.contains(shape),
                "{key} draws {shape}\nwhich the deck does not: {deck:#?}"
            );
        }
        before = frame;
    }
}

#[test]
fn a_call_that_states_its_box_has_no_frame_of_a_layout_and_is_drawn_in_its_box() {
    let files = laid_out();
    let built = build(&files, ENTRY, Some(&app_fonts())).expect("the deck builds");
    let root = tree(&files);
    let slide = summary(&built);
    let deck = nameless(&slide_xml(&built, slide));
    let cm = |x: i64, y: i64, cx: i64, cy: i64| Frame {
        x: x * 360_000,
        y: y * 360_000,
        cx: cx * 360_000,
        cy: cy * 360_000,
    };
    for (tag, component, key, design, stated) in [
        (
            "TakeawayBand",
            "KeyMessage",
            "band",
            "band",
            cm(10, 13, 20, 2),
        ),
        ("Card", "Card", "card", "basic", cm(10, 9, 8, 3)),
    ] {
        let path = path_of(&root, tag, key);
        let call = node_at(&root, &path).expect("the call");
        assert_eq!(call_frame(&built, slide, &root, &call.path), None, "{key}");
        let (shown, stands, _) = drawn_at(&files, &root, (component, &path, design), None);
        assert_eq!(stands, Some(stated), "{key}");
        assert_eq!(shown.len(), 1, "{key}: {shown:#?}");
        assert!(
            deck.contains(&shown[0]),
            "{key} draws {}\nwhich the deck does not: {deck:#?}",
            shown[0]
        );
    }
    // An element of the slide that no call drew is found like one, and a call of another slide
    // stands nowhere on this one.
    let row = path_of(&root, "Box", "row");
    let row = &node_at(&root, &row).expect("the row").path;
    let across = call_frame(&built, slide, &root, row).expect("the row's frame");
    assert_eq!((across.cx, across.cy), (26 * 360_000, 4 * 360_000));
    assert_eq!(call_frame(&built, 0, &root, row), None);
}

#[test]
fn a_call_of_the_deck_is_drawn_on_the_ground_and_in_the_colors_of_its_slide() {
    let files = replaced(
        laid_out(),
        SUMMARY,
        "<Slide layout=\"title-content\" key=\"summary\">",
        "<Slide layout=\"title-content\" key=\"summary\" background=\"#102030\">",
    );
    let root = tree(&files);
    let path = path_of(&root, "KpiTile", "held");
    let frame = Frame {
        x: 360_000,
        y: 360_000,
        cx: 1_800_000,
        cy: 1_080_000,
    };
    let (shown, _, xml) = drawn_at(&files, &root, ("KpiTile", &path, "headline"), Some(frame));
    assert!(!shown.is_empty());
    assert!(xml.contains("102030"), "{xml}");
    // The slide's title and its other blocks stay out of it.
    assert!(!xml.contains("요약") && !xml.contains("주문"), "{xml}");
}
