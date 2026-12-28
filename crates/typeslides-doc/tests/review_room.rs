//! The codes of a layout short of room (`docs/design/agent-authoring.md`, 「배치의 공간 부족」): what
//! is told, once for each layout, where its `Box` was written, on a review from nothing and on
//! one kept between builds.

use std::sync::Arc;

use typecore_doc::{Changed, Files};
use typeslides_doc::{
    Code, Diagnostic, ENTRY, InventoryCache, Memo, RenderReason, ReviewMemo, Severity, build,
    laid_slide, review,
};

use crate::common;
use crate::common::plan_deck::written as deck;
use crate::review::{at, keeping, of, reasons_of, reviewed};

/// A slide holding `body`.
fn slide(body: &str) -> String {
    format!("    <Slide layout=\"title-content\" key=\"a\">\n{body}\n    </Slide>")
}

/// `count` shapes `width` wide and 1 cm tall, keyed by `name` and their number, with `props`.
fn shapes(name: &str, count: usize, width: &str, props: &str) -> String {
    (1..=count)
        .map(|n| {
            format!(
                "        <Shape key=\"{name}{n}\" geometry=\"rect\" width=\"{width}\" height=\"1cm\" {props} />\n"
            )
        })
        .collect()
}

/// A layout `size` placed `top` down the slide, holding `items`.
fn placed(key: &str, top: &str, size: &str, items: &str) -> String {
    format!(
        "      <Box key=\"{key}\" position=\"absolute\" inset=\"{top} auto auto 2cm\" {size} gap=\"1cm\">\n{items}      </Box>"
    )
}

#[test]
fn items_past_the_room_of_their_layout_are_told_once_at_the_layout() {
    let rigid = "flexShrink={0}";
    let files = deck(
        &slide(
            &[
                // 5 + 1 + 5 + 1 + 5 cm in 12 cm.
                placed(
                    "over",
                    "2cm",
                    "width=\"12cm\" height=\"2cm\"",
                    &shapes("a", 3, "5cm", rigid),
                ),
                placed(
                    "fits",
                    "5cm",
                    "width=\"17cm\" height=\"2cm\"",
                    &shapes("b", 3, "5cm", rigid),
                ),
                // Both ways: 11 cm in 10 cm, and 1 cm in the half centimetre inside the padding.
                placed(
                    "both",
                    "8cm",
                    "width=\"10cm\" height=\"1cm\" padding=\"0.25cm 0cm\"",
                    &shapes("c", 2, "5cm", rigid),
                ),
            ]
            .join("\n"),
        ),
        "{}",
    );
    let found = reviewed(&files);
    let over = of(&found, Code::LayoutItemsOverflow);
    assert_eq!(over.len(), 2, "{over:#?}");
    assert_eq!(over[0].severity, Severity::Warning);
    assert_eq!(over[0].actual.as_deref(), Some("17cm across"));
    assert_eq!(over[0].expected, ["12cm across"]);
    assert!(over[0].measured.is_some());
    at(over[0], &files, "key=\"over\"");
    assert_eq!(over[1].actual.as_deref(), Some("11cm across, 1cm down"));
    assert_eq!(over[1].expected, ["10cm across", "0.5cm down"]);
    at(over[1], &files, "key=\"both\"");
    assert!(of(&found, Code::LayoutItemsShrunk).is_empty());
}

#[test]
fn a_gap_no_shorter_than_an_item_is_an_error_at_the_layout() {
    let row = |key: &str, top: &str, gap: &str| {
        let items = shapes(key, 3, "5cm", "");
        placed(key, top, "", &items).replace("gap=\"1cm\"", &format!("gap=\"{gap}\""))
    };
    // A row as wide as its items: 5 cm each, and one cannot be moved back by all of that.
    let body = [
        row("chevrons", "2cm", "-0.5cm"),
        row("stacked", "5cm", "-5cm"),
        row("turned", "8cm", "-6cm"),
    ];
    let files = deck(&slide(&body.join("\n")), "{}");
    let found = reviewed(&files);
    let below = of(&found, Code::GapBelowLimit);
    assert_eq!(below.len(), 2, "{below:#?}");
    assert_eq!(below[0].severity, Severity::Error);
    assert_eq!(below[0].actual.as_deref(), Some("-5cm across"));
    assert_eq!(below[0].expected, ["more than -5cm across"]);
    at(below[0], &files, "key=\"stacked\"");
    at(below[1], &files, "key=\"turned\"");
}

#[test]
fn items_made_shorter_than_they_are_written_are_information_at_the_layout() {
    let files = deck(
        &slide(
            &[
                // Five 5.25 cm items with 1 cm gaps in 24 cm take 4 cm each.
                placed(
                    "short",
                    "2cm",
                    "width=\"24cm\" height=\"2cm\"",
                    &shapes("a", 5, "5.25cm", ""),
                ),
                placed(
                    "shared",
                    "5cm",
                    "width=\"24cm\" height=\"2cm\"",
                    &shapes("b", 5, "5.25cm", "flexBasis={0} flexGrow={1}"),
                ),
            ]
            .join("\n"),
        ),
        "{}",
    );
    let found = reviewed(&files);
    let shrunk = of(&found, Code::LayoutItemsShrunk);
    assert_eq!(shrunk.len(), 1, "{shrunk:#?}");
    assert_eq!(shrunk[0].severity, Severity::Info);
    assert_eq!(shrunk[0].actual.as_deref(), Some("4cm, 4cm, 4cm, 4cm, 4cm"));
    assert_eq!(shrunk[0].expected, ["5.25cm"; 5]);
    at(shrunk[0], &files, "key=\"short\"");
    assert!(of(&found, Code::LayoutItemsOverflow).is_empty());
}

/// The layout of the slide itself is told of where the slide was written, and one a document
/// component writes for each call of the component.
#[test]
fn the_slides_own_layout_and_a_document_components_are_told_of() {
    let mut files = deck(
        "    <Slide layout=\"title-content\" key=\"own\">\n      <Shape key=\"wide\" geometry=\"rect\" width=\"40cm\" height=\"1cm\" flexShrink={0} />\n    </Slide>\n    <Slide layout=\"title-content\" key=\"parts\">\n      <Row at=\"2cm auto auto 2cm\" />\n    </Slide>\n    <Slide layout=\"title-content\" key=\"more\">\n      <Row at=\"8cm auto auto 2cm\" />\n    </Slide>",
        "{}",
    );
    let entry = String::from_utf8(files["deck.tsx"].clone()).unwrap();
    let row = placed(
        "row",
        "2cm",
        "width=\"12cm\" height=\"2cm\"",
        &shapes("a", 3, "5cm", "flexShrink={0}"),
    )
    .replace("inset=\"2cm auto auto 2cm\"", "inset={at}");
    let entry = entry.replace(
        "export default (",
        &format!("function Row({{ at }}) {{\n  return (\n{row}\n  );\n}}\n\nexport default ("),
    );
    files.insert("deck.tsx".into(), entry.into_bytes());
    common::pin(&mut files);
    let found = reviewed(&files);
    let over = of(&found, Code::LayoutItemsOverflow);
    assert_eq!(over.len(), 3, "{over:#?}");
    at(over[0], &files, "key=\"own\"");
    for d in &over[1..] {
        at(d, &files, "key=\"row\"");
        assert_eq!(d.call_stack.len(), 1, "{d:#?}");
    }
    assert_ne!(over[1].call_stack, over[2].call_stack);
}

/// A library component lays its own parts out: what it makes shorter in a narrow place is not
/// the deck's to change.
#[test]
fn the_layouts_a_library_component_makes_are_not_told_of() {
    let files = deck(
        &slide(
            r#"      <Hierarchy key="org" position="absolute" inset="2cm auto auto 2cm" width="8cm" nodeWidth="4cm" items={[{ text: "A", items: ["B", "C", "D"] }]} />"#,
        ),
        "{}",
    );
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}"));
    let (_, laid) = laid_slide(&built, 0).expect("the slide is laid out");
    let short = |key| !laid.shrunk_in(key).is_empty() || !laid.overflow(key).is_empty();
    assert!(
        laid.nodes.keys().any(short),
        "a row of the component is short of room"
    );
    let found = review(&built, &files, None);
    let told = found
        .iter()
        .filter(|d| [Code::LayoutItemsOverflow, Code::LayoutItemsShrunk].contains(&d.code));
    assert_eq!(told.collect::<Vec<_>>(), Vec::<&Diagnostic>::new());
}

/// A finding the deck keeps marks what the layout has no room for: the item past its end, and
/// the item laid out shorter, not the ones beside them.
#[test]
fn a_kept_finding_marks_the_items_the_layout_has_no_room_for() {
    let slides = slide(
        &[
            placed(
                "over",
                "2cm",
                "width=\"12cm\" height=\"2cm\"",
                &shapes("a", 3, "5cm", "flexShrink={0}"),
            ),
            placed(
                "short",
                "5cm",
                "width=\"8cm\" height=\"2cm\"",
                &(shapes("b", 1, "5cm", "flexShrink={0}") + &shapes("c", 1, "5cm", "")),
            ),
        ]
        .join("\n"),
    );
    let reasons = |code: &str| {
        let files = deck(&slides, &keeping(code, "deck.tsx", ""));
        ["a1", "a2", "a3", "b1", "c1"]
            .into_iter()
            .filter(|key| reasons_of(&files, key).contains(&RenderReason::KeptWarning))
            .collect::<Vec<_>>()
    };
    assert_eq!(reasons("layout-items-overflow"), ["a3"]);
    assert_eq!(reasons("layout-items-shrunk"), ["c1"]);
}

/// What a review keeps of a slide is told where the layout stands now, and an edit of the
/// layout tells again of its slide alone.
#[test]
fn a_kept_review_tells_of_a_layout_where_its_box_stands_now() {
    let row = |props: &str| {
        placed(
            "row",
            "2cm",
            "width=\"12cm\" height=\"2cm\"",
            &shapes("a", 3, "5cm", props),
        )
    };
    let text = |above: &str, props: &str| {
        let other = "    <Slide layout=\"title-content\" key=\"z\" />";
        deck(&format!("{other}\n{above}{}", slide(&row(props))), "{}")
    };
    let (mut memo, mut kept) = (Memo::default(), ReviewMemo::default());
    let mut cache = InventoryCache::default();
    let mut step = |files: &Files| {
        let built = memo
            .build(files, ENTRY, None, &Changed::All)
            .expect("the deck builds");
        let before = kept.read();
        let found: Vec<Diagnostic> = kept
            .review(&built, files, None, memo.document_faces(), &mut cache)
            .into_iter()
            .map(Arc::unwrap_or_clone)
            .collect();
        assert_eq!(found, review(&built, files, None));
        (found, kept.read() - before)
    };
    let first = text("", "flexShrink={0}");
    let (found, _) = step(&first);
    at(
        of(&found, Code::LayoutItemsOverflow)[0],
        &first,
        "key=\"row\"",
    );

    let lower = text("    {/* The row. */}\n", "flexShrink={0}");
    let (found, read) = step(&lower);
    assert_eq!(read, 0, "a slide built the same is not read again");
    at(
        of(&found, Code::LayoutItemsOverflow)[0],
        &lower,
        "key=\"row\"",
    );

    let shrinking = text("    {/* The row. */}\n", "");
    let (found, read) = step(&shrinking);
    assert_eq!(read, 1, "only the slide of the layout is read again");
    assert!(of(&found, Code::LayoutItemsOverflow).is_empty());
    at(
        of(&found, Code::LayoutItemsShrunk)[0],
        &shrinking,
        "key=\"row\"",
    );
}
