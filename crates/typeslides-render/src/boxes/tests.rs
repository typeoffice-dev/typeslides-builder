//! Element boxes, the element at a point, and the words of a drawn slide
//! put on it (SlideGlance 1's `a_node_rect_is_its_box_in_the_pixels_the_document_is_drawn_in`,
//! `a_turned_node_reports_the_box_that_covers_it`,
//! `a_group_child_is_boxed_where_the_group_puts_it`,
//! `an_id_drawn_twice_answers_the_union`,
//! `the_smallest_box_holding_the_point_answers`,
//! `a_characters_box_is_its_place_in_the_body_where_the_slide_puts_the_shape`,
//! `a_ranges_box_is_the_words_own_rectangle_turned_the_way_the_shape_is`,
//! `a_search_finds_the_words_the_slide_draws_and_boxes_them`,
//! `a_search_finds_a_tables_words_by_cell_and_excerpts_every_hit` and
//! `a_text_range_covers_what_the_deck_named_rather_than_what_was_drawn`).

use typecore_draw::{Item, NodeKey, Point, Rect};

use super::search::SearchExcerpt;
use super::text::{SlideText, TextRange};
use super::{ElementBox, element_at, element_boxes, node};
use crate::slide::drawer_tests::text::Fonts;
use crate::slide::{RenderOptions, Rendered, render_slide};
use crate::table::tests::{frame_at, tbl, tc, words};
use crate::test_support::{Fixture, rect_shape};

const FILL: &str =
    r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln><a:noFill/></a:ln>"#;

fn key(text: &str) -> NodeKey {
    NodeKey::new(text).expect("a key")
}

fn close(a: Rect, b: Rect) -> bool {
    [
        (a.x, b.x),
        (a.y, b.y),
        (a.width, b.width),
        (a.height, b.height),
    ]
    .iter()
    .all(|(p, q)| (p - q).abs() < 1e-6)
}

/// `slide` drawn in DejaVu Sans as Calibri, its text geometry recorded.
fn drawn(slide: String) -> Rendered {
    let fonts = Fonts::new();
    let options = RenderOptions {
        text_geometry: true,
        ..fonts.options()
    };
    render_slide(
        &Fixture {
            slide,
            ..Fixture::default()
        }
        .deck(),
        0,
        &options,
    )
    .expect("a slide")
}

fn boxes(drawn: &Rendered) -> Vec<ElementBox> {
    element_boxes(&drawn.list, drawn.faces.as_slice()).expect("the faces")
}

/// A shape at `(x, y, w, h)` px holding one paragraph of `text`, its
/// `a:xfrm` stating `xfrm`'s attributes.
fn text_shape(id: u32, at: (i64, i64, i64, i64), xfrm: &str, text: &str) -> String {
    rect_shape(id, at, "", "")
        .replace("<a:xfrm>", &format!("<a:xfrm {xfrm}>"))
        .replace(
            "</p:sp>",
            &format!(
                r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1800"/><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>"#
            ),
        )
}

#[test]
fn an_elements_box_is_what_it_draws_in_the_slides_pixels() {
    let d = drawn(rect_shape(2, (96, 48, 192, 96), "", FILL));
    let found = boxes(&d);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].key, key("slide/0"));
    assert_eq!(found[0].top, found[0].key);
    assert_eq!(found[0].rect, Some(Rect::new(96.0, 48.0, 192.0, 96.0)));
}

#[test]
fn a_turned_element_reports_the_box_that_covers_it() {
    let shape = rect_shape(2, (100, 100, 200, 100), "", FILL)
        .replace("<a:xfrm>", r#"<a:xfrm rot="5400000">"#);
    let d = drawn(shape);
    let rect = boxes(&d)[0].rect.expect("a box");
    // A quarter turn about the centre (200, 150): 100 wide, 200 tall.
    assert!(
        close(rect, Rect::new(150.0, 50.0, 100.0, 200.0)),
        "{rect:?}"
    );
}

#[test]
fn a_group_child_is_boxed_where_the_group_puts_it() {
    let e = 9525;
    let child = rect_shape(3, (0, 0, 100, 50), "", FILL);
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/><a:chOff x="0" y="0"/><a:chExt cx="{}" cy="{}"/></a:xfrm></p:grpSpPr>{child}</p:grpSp>"#,
        50 * e,
        20 * e,
        200 * e,
        100 * e,
        100 * e,
        50 * e
    );
    let d = drawn(group);
    let found = boxes(&d);
    let keys: Vec<(&str, &str)> = found
        .iter()
        .map(|b| (b.key.as_str(), b.top.as_str()))
        .collect();
    assert_eq!(keys, [("slide/0", "slide/0"), ("slide/0.0", "slide/0")]);
    // The group doubles its child space: the child covers the group's box.
    let expected = Rect::new(50.0, 20.0, 200.0, 100.0);
    assert!(close(found[1].rect.expect("a box"), expected), "{found:?}");
    assert!(close(found[0].rect.expect("a box"), expected));
    let (at, child) = node(&d.list, &key("slide/0.0")).expect("the child's node");
    assert_eq!(child.key, Some(key("slide/0.0")));
    let origin = at.then(child.transform).apply(Point::new(0.0, 0.0));
    assert!((origin.x - 50.0).abs() < 1e-9 && (origin.y - 20.0).abs() < 1e-9);
    assert!(node(&d.list, &key("slide/9")).is_none());
}

fn b(text: &str, x: f64, y: f64, w: f64, h: f64) -> ElementBox {
    ElementBox {
        key: key(text),
        top: key(text),
        rect: Some(Rect::new(x, y, w, h)),
    }
}

/// The smallest of three nested boxes, an edge counted in, a point outside
/// every box, a tie of areas going to the first box drawn, and a group that
/// draws nothing never answering.
#[test]
fn the_smallest_box_holding_the_point_answers() {
    let boxes = [
        b("a", 0.0, 0.0, 960.0, 540.0),
        b("b", 100.0, 100.0, 400.0, 200.0),
        b("c", 150.0, 150.0, 100.0, 50.0),
    ];
    let at = |x, y| element_at(&boxes, x, y).map(NodeKey::as_str);
    assert_eq!(at(160.0, 160.0), Some("c"), "innermost");
    assert_eq!(at(300.0, 250.0), Some("b"), "middle");
    assert_eq!(at(10.0, 10.0), Some("a"), "outermost");
    assert_eq!(at(250.0, 200.0), Some("c"), "an edge counts");
    assert_eq!(at(970.0, 10.0), None, "outside");
    let tie = [
        b("first", 0.0, 0.0, 10.0, 10.0),
        b("second", 5.0, 5.0, 10.0, 10.0),
    ];
    assert_eq!(
        element_at(&tie, 7.0, 7.0).map(NodeKey::as_str),
        Some("first")
    );
    let empty = [ElementBox {
        rect: None,
        ..b("none", 0.0, 0.0, 1.0, 1.0)
    }];
    assert_eq!(element_at(&empty, 0.5, 0.5), None);
}

/// Where the list draws the first glyph of its first run, on the slide.
fn first_glyph_origin(d: &Rendered) -> Point {
    fn find(items: &[Item], at: typecore_draw::Affine) -> Option<Point> {
        items.iter().find_map(|item| match item {
            Item::Glyphs(run) => run
                .glyphs()
                .first()
                .map(|g| at.apply(Point::new(run.origin().x + g.x, run.origin().y + g.y))),
            Item::Group(g) => find(&g.items, at.then(g.transform)),
            _ => None,
        })
    }
    find(&d.list.items, typecore_draw::Affine::IDENTITY).expect("a glyph")
}

#[test]
fn a_characters_box_is_its_place_in_the_body_where_the_slide_puts_the_shape() {
    let d = drawn(text_shape(2, (200, 100, 400, 100), "", "Hello world"));
    let text = SlideText::new(&d.list, &d.text);
    let chars = text.char_boxes();
    assert_eq!(
        chars.iter().map(|c| c.char.text).collect::<String>(),
        "Hello world"
    );
    assert!(chars.iter().all(|c| c.key == "slide/0" && c.cell.is_none()));
    let origin = first_glyph_origin(&d);
    let first = chars[0].rect;
    assert!((first.x - origin.x).abs() < 1e-6, "{first:?} {origin:?}");
    assert!(first.y < origin.y && first.bottom() > origin.y);
    // Moving the shape moves its words by as much.
    let moved = drawn(text_shape(2, (260, 140, 400, 100), "", "Hello world"));
    let again = SlideText::new(&moved.list, &moved.text).char_boxes();
    assert!((again[0].rect.x - first.x - 60.0).abs() < 1e-6);
    assert!((again[0].rect.y - first.y - 40.0).abs() < 1e-6);
}

/// A flipped shape mirrors its geometry and not its words (a vertical flip
/// turns them half round): the first character's box stands over the
/// glyph drawn for it, and a horizontal flip keeps the words reading from
/// the left.
#[test]
fn a_flipped_shapes_boxes_stand_over_its_words_as_drawn() {
    for flip in [r#"flipH="1""#, r#"flipV="1""#, r#"flipH="1" flipV="1""#] {
        let d = drawn(text_shape(2, (200, 100, 400, 100), flip, "Hello"));
        let chars = SlideText::new(&d.list, &d.text).char_boxes();
        let origin = first_glyph_origin(&d);
        let first = chars[0].rect;
        let inside = |v: f64, from: f64, to: f64| v >= from - 1e-6 && v <= to + 1e-6;
        assert!(
            inside(origin.x, first.x, first.right()) && inside(origin.y, first.y, first.bottom()),
            "{flip}: {first:?} {origin:?}"
        );
    }
    let d = drawn(text_shape(2, (200, 100, 400, 100), r#"flipH="1""#, "Hello"));
    let chars = SlideText::new(&d.list, &d.text).char_boxes();
    assert!((chars[0].rect.x - first_glyph_origin(&d).x).abs() < 1e-6);
    assert!(chars[0].rect.x < chars[4].rect.x, "read from the left");
}

#[test]
fn a_ranges_box_is_the_words_own_rectangle_turned_the_way_the_shape_is() {
    let d = drawn(text_shape(
        2,
        (200, 100, 400, 100),
        r#"rot="2700000""#,
        "Hello world",
    ));
    let text = SlideText::new(&d.list, &d.text);
    let ranged = text.range_boxes("slide/0", 0, 5);
    assert_eq!(ranged.len(), 1, "one line");
    // The union taken in the frame and turned once is no larger than the
    // union of each character's turned box.
    let chars = text.char_boxes();
    let separately = chars[..5]
        .iter()
        .map(|c| c.rect)
        .reduce(Rect::union)
        .expect("five boxes");
    assert!(
        separately.contains_rect(ranged[0]),
        "{ranged:?} {separately:?}"
    );
    // It is the words' own rectangle in the shape's frame, turned with the
    // shape.
    let placed = &d.text[0];
    let in_frame = placed.boxes[..5]
        .iter()
        .map(|c| c.rect)
        .reduce(Rect::union)
        .expect("five boxes");
    let (at, group) = node(&d.list, &key("slide/0")).expect("the shape");
    let turned = at.then(group.transform).then(placed.at).covering(in_frame);
    assert!(close(ranged[0], turned), "{ranged:?} {turned:?}");
    assert!(
        ranged[0].height > in_frame.height * 1.5,
        "turned 45 degrees"
    );
    assert!(text.range_boxes("slide/0", 20, 30).is_empty());
    assert!(text.range_boxes("slide/9", 0, 5).is_empty());
}

#[test]
fn a_search_finds_the_words_the_slide_draws_and_boxes_them() {
    let d = drawn(text_shape(
        2,
        (0, 0, 400, 100),
        "",
        "Hello world, hello WORLD",
    ));
    let text = SlideText::new(&d.list, &d.text);
    let hits = text.search("world");
    assert_eq!(
        hits.iter().map(|h| (h.from, h.to)).collect::<Vec<_>>(),
        [(6, 11), (19, 24)]
    );
    assert_eq!(hits[0].key, "slide/0");
    assert_eq!(hits[0].boxes, text.range_boxes("slide/0", 6, 11));
    assert_eq!(
        hits[1].excerpt,
        SearchExcerpt {
            before: "Hello world, hello ".to_owned(),
            matched: "WORLD".to_owned(),
            after: String::new(),
            cut_before: false,
            cut_after: false,
        }
    );
    assert!(text.search("").is_empty());
    assert!(text.search("absent").is_empty());
}

/// A search runs across neither a line break nor a paragraph's end: PowerPoint 16.114 finds no
/// 「alpha」 in 「al」, a line break and 「pha」, and none across two paragraphs.
#[test]
fn a_search_does_not_run_across_a_line_break_or_a_paragraphs_end() {
    let run = r#"</a:t></a:r><a:br><a:rPr lang="en-US" sz="1800"/></a:br><a:r><a:rPr lang="en-US" sz="1800"/><a:t>"#;
    let next = r#"</a:t></a:r></a:p><a:p><a:r><a:rPr lang="en-US" sz="1800"/><a:t>"#;
    let d = drawn(text_shape(
        2,
        (0, 0, 400, 200),
        "",
        &format!("al{run}pha beta{next}gamma"),
    ));
    let text = SlideText::new(&d.list, &d.text);
    assert!(
        text.search("alpha").is_empty(),
        "{:?}",
        text.search("alpha")
    );
    assert!(text.search("betagamma").is_empty());
    assert_eq!(text.search("pha").len(), 1);
    assert_eq!(text.search("gamma").len(), 1);
}

/// A field's words are not searched: PowerPoint 16.114 finds neither 「1」 nor 「world 1」 where a
/// slide number field draws the 1 after 「world 」, and finds 「world」.
#[test]
fn a_search_does_not_find_a_fields_words() {
    let field = r#"</a:t></a:r><a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum"><a:rPr lang="en-US" sz="1800"/><a:t>1</a:t></a:fld><a:r><a:rPr lang="en-US" sz="1800"/><a:t>"#;
    let d = drawn(text_shape(
        2,
        (0, 0, 400, 200),
        "",
        &format!("world {field} end"),
    ));
    let text = SlideText::new(&d.list, &d.text);
    let shown: String = text
        .char_boxes()
        .iter()
        .filter(|c| c.char.field)
        .map(|c| c.char.text)
        .collect();
    assert!(!shown.is_empty(), "the field draws its words");
    assert!(text.search(&shown).is_empty(), "{:?}", text.search(&shown));
    assert!(text.search(&format!("world {shown}")).is_empty());
    assert_eq!(text.search("world").len(), 1);
    assert_eq!(text.search("end").len(), 1);
}

#[test]
fn a_search_finds_a_tables_words_by_cell_and_excerpts_every_hit() {
    let table = frame_at(
        (0, 0),
        &tbl(
            ">",
            &[200, 200],
            &[(
                40,
                vec![
                    tc("", &words("", "alpha")),
                    tc("", &words("", "beta alpha")),
                ],
            )],
        ),
    );
    let d = drawn(table);
    let text = SlideText::new(&d.list, &d.text);
    let hits = text.search("ALPHA");
    assert_eq!(
        hits.iter()
            .map(|h| (h.cell, h.from, h.to, h.excerpt.before.as_str()))
            .collect::<Vec<_>>(),
        [(Some((0, 0)), 0, 5, ""), (Some((0, 1)), 5, 10, "beta ")]
    );
    assert!(
        hits.iter()
            .all(|h| h.key == "slide/0" && h.boxes.len() == 1)
    );
    // A table's words are addressed by cell, never as the shape's.
    assert!(text.range_boxes("slide/0", 0, 5).is_empty());
}

#[test]
fn a_text_range_covers_what_the_deck_named_rather_than_what_was_drawn() {
    let two = text_shape(2, (0, 0, 600, 200), "", "first").replace(
        "</a:p></p:txBody>",
        r#"</a:p><a:p><a:r><a:rPr lang="en-US" sz="1800"/><a:t>second </a:t></a:r><a:r><a:rPr lang="en-US" sz="3600"/><a:t>third</a:t></a:r></a:p></p:txBody>"#,
    );
    let d = drawn(two);
    let text = SlideText::new(&d.list, &d.text);
    let paragraphs = text.text_range_boxes("slide/0", TextRange::Paragraphs { start: 1, end: 1 });
    let run = text.text_range_boxes(
        "slide/0",
        TextRange::Run {
            paragraph: 1,
            run: 1,
        },
    );
    let chars = text.text_range_boxes("slide/0", TextRange::Characters { start: 0, end: 4 });
    assert_eq!(paragraphs.len(), 1);
    assert_eq!(run.len(), 1);
    assert!(paragraphs[0].contains_rect(run[0]));
    assert_eq!(chars, text.range_boxes("slide/0", 0, 5));
    // The part frame of the large run is 1.5 of its size tall, and its
    // flight 2.175 of it, both about the same centre.
    let size = 36.0 * 96.0 / 72.0;
    let frame = text
        .part_frame(
            "slide/0",
            TextRange::Run {
                paragraph: 1,
                run: 1,
            },
        )
        .expect("a frame");
    let flight = text
        .part_flight(
            "slide/0",
            TextRange::Run {
                paragraph: 1,
                run: 1,
            },
        )
        .expect("a flight");
    assert!((frame.height - 1.5 * size).abs() < 1e-6, "{frame:?}");
    assert!((flight.height - 2.175 * size).abs() < 1e-6);
    assert!((flight.width - frame.width - 1.25 * size).abs() < 1e-6);
    assert!(
        text.part_frame("slide/0", TextRange::Paragraphs { start: 5, end: 6 })
            .is_none()
    );
}

#[test]
fn a_shapes_middle_dot_breaks_are_reviewed_and_nothing_is_recorded_unless_asked() {
    let shape = text_shape(2, (0, 0, 130, 200), "", "alpha beta (one · two · three)");
    let d = drawn(shape.clone());
    assert!(!d.item_breaks.is_empty(), "the group breaks inside");
    // A drawing records its own slide's words, one box a character, and
    // drawing again K times records the same, nothing carried over.
    let count = |r: &Rendered| r.text.iter().map(|p| p.boxes.len()).sum::<usize>();
    // Every character but the spaces the lines break at.
    assert!(count(&d) > 24 && count(&d) < 30, "{}", count(&d));
    for _ in 0..8 {
        let again = drawn(shape.clone());
        assert_eq!(
            (count(&again), again.item_breaks.len()),
            (count(&d), d.item_breaks.len())
        );
    }
    assert!(
        d.item_breaks
            .iter()
            .all(|f| f.key == "slide/0" && f.cell.is_none())
    );
    let fonts = Fonts::new();
    let plain = render_slide(
        &Fixture {
            slide: shape,
            ..Fixture::default()
        }
        .deck(),
        0,
        &fonts.options(),
    )
    .expect("a slide");
    assert!(plain.text.is_empty() && plain.item_breaks.is_empty());
    assert_eq!(plain.list, d.list, "recording changes nothing drawn");
}

/// The middle of a caret on the slide.
fn caret_middle(c: typecore_text::editing::Caret) -> Point {
    Point::new((c.from.x + c.to.x) / 2.0, (c.from.y + c.to.y) / 2.0)
}

/// A body's caret stands on the slide where its characters are drawn, and
/// a press on it picks its place, through a shape turned 45 degrees too.
#[test]
fn a_bodys_caret_stands_where_its_characters_are_drawn_on_the_slide() {
    use typecore_text::editing::TextPos;
    for xfrm in ["", r#"rot="2700000""#] {
        let d = drawn(text_shape(2, (200, 100, 400, 100), xfrm, "Hello world"));
        let text = SlideText::new(&d.list, &d.text);
        let body = text.body("slide/0", None).expect("the shape's body");
        assert!(text.body("slide/0", Some((0, 0))).is_none());
        assert!(text.body("slide/9", None).is_none());
        let first = body.caret(TextPos::new(0, 0)).expect("a caret");
        // The caret before a character is its box's leading edge, on the
        // slide as the box is.
        let start = d.text[0].boxes[0].rect;
        let at = d.text[0].at;
        let (group_at, group) = node(&d.list, &key("slide/0")).expect("the shape");
        let to_slide = group_at.then(group.transform).then(at);
        let expected = to_slide.apply(Point::new(start.x, start.y));
        assert!(
            (first.from.x - expected.x).abs() < 1e-6 && (first.from.y - expected.y).abs() < 1e-6,
            "{xfrm}: {first:?} {expected:?}"
        );
        for offset in 0..=11 {
            let pos = TextPos::new(0, offset);
            let c = body.caret(pos).expect("a caret");
            assert_eq!(body.hit(caret_middle(c)).offset, offset, "{xfrm}: {offset}");
        }
    }
}

/// A shape whose body holds no text draws nothing for it, yet a caret
/// stands in it once its geometry is recorded; the drawing is the same
/// with the geometry recorded or not.
#[test]
fn an_empty_shape_takes_a_caret_and_draws_nothing_more() {
    use typecore_text::editing::TextPos;
    let empty = rect_shape(2, (200, 100, 400, 100), "", FILL).replace(
        "</p:sp>",
        r#"<p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle/><a:p><a:pPr algn="ctr"/></a:p></p:txBody></p:sp>"#,
    );
    let d = drawn(empty.clone());
    let text = SlideText::new(&d.list, &d.text);
    let body = text
        .body("slide/0", None)
        .expect("an empty body is recorded");
    let caret = body.caret(TextPos::new(0, 0)).expect("a caret");
    let middle = caret_middle(caret);
    assert!((middle.x - 400.0).abs() < 1e-6, "centred across: {caret:?}");
    assert!((middle.y - 150.0).abs() < 20.0, "centred down: {caret:?}");
    assert_eq!(body.hit(Point::new(210.0, 110.0)), TextPos::new(0, 0));
    let fonts = Fonts::new();
    let plain = render_slide(
        &Fixture {
            slide: empty,
            ..Fixture::default()
        }
        .deck(),
        0,
        &fonts.options(),
    )
    .expect("a slide");
    assert_eq!(
        plain.list, d.list,
        "recording the geometry draws nothing more"
    );
    assert!(plain.text.is_empty());
}

/// An empty table cell takes a caret too, addressed by its cell.
#[test]
fn an_empty_table_cell_takes_a_caret() {
    use typecore_text::editing::TextPos;
    let empty_cell = r#"<a:txBody><a:bodyPr/><a:lstStyle/><a:p/></a:txBody>"#;
    let table = frame_at(
        (0, 0),
        &tbl(
            ">",
            &[200, 200],
            &[(40, vec![tc("", &words("", "alpha")), tc("", empty_cell)])],
        ),
    );
    let d = drawn(table);
    let text = SlideText::new(&d.list, &d.text);
    let cell = text
        .body("slide/0", Some((0, 1)))
        .expect("the empty cell's body");
    let caret = cell.caret(TextPos::new(0, 0)).expect("a caret");
    let full = text
        .body("slide/0", Some((0, 0)))
        .expect("the first cell's body");
    let before = full.caret(TextPos::new(0, 0)).expect("a caret");
    assert!(caret.from.x > before.from.x + 150.0, "{caret:?} {before:?}");
}

/// A drawing key names its element's site: the part by its key in the
/// deck, then its place in the part's shape tree, a group's children
/// counted inside it.
#[test]
fn a_key_names_its_elements_site() {
    use std::collections::BTreeMap;
    use std::sync::Arc;
    use typecore_registry::part::PartId;
    use typecore_registry::sites::{PartSites, ShapeSite, Sites, UnitTable};
    use typeslides_registry::kinds::{MASTER, PageMaster, SLIDE, layout_id};
    let mut deck = Fixture::default().deck();
    deck.notes_master = Some(Default::default());
    let site = |part: &PartId, location: &[usize], component: &str| ShapeSite {
        part: part.clone(),
        location: location.to_vec(),
        site: Default::default(),
        component: component.to_owned(),
    };
    let first = &deck.masters[0];
    let (slide_id, master_id) = (
        PartId::new(SLIDE, &deck.slides[0].key),
        PartId::new(MASTER, &first.key),
    );
    let layout_id = layout_id(&first.key, &first.layouts[0].key);
    let slide = vec![
        site(&slide_id, &[0], "Group"),
        site(&slide_id, &[0, 1], "Shape"),
    ];
    let master: Arc<[ShapeSite]> = Arc::from(vec![
        site(&layout_id, &[2], "Shape"),
        site(&master_id, &[0], "Picture"),
    ]);
    let notes_id = PageMaster::Notes.id();
    let notes: Arc<[ShapeSite]> = Arc::from(vec![site(&notes_id, &[1], "Shape")]);
    let sites = Sites {
        shapes: slide.iter().chain(master.iter()).cloned().collect(),
        parts: PartSites {
            units: vec![Arc::from(slide)],
            outside: Arc::new(BTreeMap::from([
                (master_id, Arc::clone(&master)),
                (layout_id, Arc::clone(&master)),
                (notes_id, notes),
            ])),
            table: Arc::new(UnitTable::of(
                deck.slides
                    .iter()
                    .map(|s| PartId::new(SLIDE, &s.key))
                    .collect(),
                vec![None; deck.slides.len()],
                None,
            )),
        },
        ..Sites::default()
    };
    let component = |key: &str| super::site_of(&sites, &deck, key).map(|s| s.component.as_str());
    assert_eq!(component("slide/0"), Some("Group"));
    assert_eq!(component("slide/0.1"), Some("Shape"));
    assert_eq!(component("layout/2"), Some("Shape"));
    assert_eq!(component("master/0"), Some("Picture"));
    assert_eq!(component("notesMaster/1"), Some("Shape"));
    assert_eq!(component("handoutMaster/1"), None, "the deck holds none");
    assert_eq!(component("slide/0.0"), None, "no element there");
    assert_eq!(component("slide/c0"), None, "a form control");
    assert_eq!(component("notes/0"), None, "no such part");
    assert_eq!(component("slide"), None);
    // Every key a drawing gives its elements names a site.
    let child = rect_shape(3, (0, 0, 100, 50), "", FILL);
    let group = format!(
        r#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}{child}</p:grpSp>"#,
        rect_shape(4, (0, 0, 10, 10), "", FILL)
    );
    let d = drawn(group);
    for b in boxes(&d) {
        assert!(component(b.key.as_str()).is_some(), "{}", b.key.as_str());
    }
}
