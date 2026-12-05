//! `same_deck` at each tier over the quarterly deck and copies of it with one change.

use std::path::Path;

use typecore_doc::Built;
use typecore_doc::Files;
use typecore_doc::{FieldPath, Tier};
use typeslides_doc::{ENTRY, build, element_field_path, read_folder, same_deck};

fn quarterly() -> Files {
    read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
        .expect("the quarterly deck reads")
}

/// The quarterly deck built with one replacement in one file.
fn built(file: &str, from: &str, to: &str) -> Built {
    let mut files = quarterly();
    let text = String::from_utf8(files[file].clone()).expect("UTF-8");
    assert!(text.contains(from), "{from} is not in {file}");
    files.insert(file.into(), text.replacen(from, to, 1).into_bytes());
    build(&files, ENTRY, None).expect("the deck builds")
}

const SUMMARY: &str = "slides/summary.tsx";

fn paths(tier: &Tier, a: &Built, b: &Built) -> Vec<String> {
    match same_deck(a, b, tier) {
        Ok(()) => Vec::new(),
        Err(ds) => ds.into_iter().map(|d| d.path.0).collect(),
    }
}

#[test]
fn a_deck_is_the_same_as_itself_at_every_tier() {
    let a = build(&quarterly(), ENTRY, None).expect("the deck builds");
    let b = build(&quarterly(), ENTRY, None).expect("the deck builds");
    for tier in [
        Tier::Package,
        Tier::Identity,
        Tier::Field(vec![]),
        Tier::Content,
    ] {
        assert_eq!(same_deck(&a, &b, &tier), Ok(()), "{tier:?}");
    }
}

#[test]
fn a_frame_change_differs_only_under_its_shape_by_key() {
    let a = built(SUMMARY, "", "");
    let b = built(
        SUMMARY,
        "width: \"12cm\", height: \"8cm\"",
        "width: \"13cm\", height: \"8cm\"",
    );
    let found = paths(&Tier::Identity, &a, &b);
    assert!(!found.is_empty());
    assert!(
        found
            .iter()
            .all(|p| p.starts_with("slide:summary/shape:points/")),
        "{found:#?}"
    );
    assert!(
        found.contains(&"slide:summary/shape:points/spPr/xfrm/ext@cx".to_string()),
        "{found:#?}"
    );
    // Each difference once, though both decks name the part.
    let mut unique = found.clone();
    unique.dedup();
    assert_eq!(unique, found);
    // Accepted where the paths cover the change, refused where they name another shape.
    let points = Tier::Field(vec![FieldPath::new("slide:summary/shape:points/spPr")]);
    assert_eq!(same_deck(&a, &b, &points), Ok(()));
    let table = Tier::Field(vec![FieldPath::new("slide:summary/shape:table")]);
    assert_eq!(paths(&table, &a, &b), found);
    // The package differs in the slide part; the content does not change.
    assert!(paths(&Tier::Package, &a, &b).contains(&"slide:summary".to_string()));
    assert_eq!(same_deck(&a, &b, &Tier::Content), Ok(()));
}

#[test]
fn the_content_tier_sees_text_and_table_cells_and_not_layout() {
    let a = built(SUMMARY, "", "");
    let title = built(SUMMARY, "<Title>요약</Title>", "<Title>정리</Title>");
    assert_eq!(
        paths(&Tier::Content, &a, &title),
        ["slide:summary/paragraphs"]
    );
    let cell = built(SUMMARY, "[\"합계\", \"30\", 36]", "[\"합계\", \"31\", 36]");
    assert_eq!(paths(&Tier::Content, &a, &cell), ["slide:summary/tables"]);
    // Two paragraphs swapped between places are the same multiset.
    let moved = built(
        SUMMARY,
        "items={[\"매출 12% 증가\", { text: \"신규 고객\", items: [\"국내 40곳\", \"해외 12곳\"] }, \"재고 회전 개선\"]}",
        "items={[\"재고 회전 개선\", { text: \"신규 고객\", items: [\"국내 40곳\", \"해외 12곳\"] }, \"매출 12% 증가\"]}",
    );
    assert_eq!(same_deck(&a, &moved, &Tier::Content), Ok(()));
    assert!(same_deck(&a, &moved, &Tier::Identity).is_err());
}

#[test]
fn shape_numbers_made_from_a_new_key_are_the_same_deck_in_canonical_form() {
    // Keying the title changes its shape number (made from its key) and nothing else the
    // part holds, so the decks are one deck once shape numbers are renumbered.
    let a = built(SUMMARY, "", "");
    let b = built(
        SUMMARY,
        "<Title>요약</Title>",
        "<Title key=\"heading\">요약</Title>",
    );
    assert!(same_deck(&a, &b, &Tier::Package).is_err());
    assert_eq!(same_deck(&a, &b, &Tier::Identity), Ok(()));
}

#[test]
fn an_element_is_named_by_its_slide_and_shape_keys() {
    let a = built(SUMMARY, "", "");
    let points = a
        .sites
        .shapes
        .iter()
        .find(|s| s.site.element.as_ref().and_then(|e| e.key.as_deref()) == Some("points"))
        .and_then(|s| s.site.source.clone())
        .expect("the bullet list was written");
    assert_eq!(
        element_field_path(&a, &points),
        Some(FieldPath::new("slide:summary/shape:points"))
    );
}

#[test]
fn the_parts_a_slide_relates_are_named_under_it() {
    // A diagram's own parts change with its frame; they are the plan slide's.
    let a = built("slides/plan.tsx", "", "");
    let b = built(
        "slides/plan.tsx",
        "width: \"20cm\", height: \"6cm\"",
        "width: \"19cm\", height: \"6cm\"",
    );
    let found = paths(&Tier::Identity, &a, &b);
    assert!(found.iter().any(|p| p.contains("/diagrams[")), "{found:#?}");
    assert!(
        found.iter().all(|p| p.starts_with("slide:plan/")),
        "{found:#?}"
    );
}

#[test]
fn slides_are_matched_by_key_wherever_the_deck_puts_them() {
    let a = built("deck.tsx", "", "");
    let b = built(
        "deck.tsx",
        "      <Charts />\n      <Media />",
        "      <Media />\n      <Charts />",
    );
    assert_eq!(paths(&Tier::Identity, &a, &b), ["slides"]);
    // A slide changed after the move is reported at its key.
    let c = built("slides/charts.tsx", "[12, 15, 18, 21]", "[12, 15, 18, 22]");
    let found = paths(&Tier::Identity, &a, &c);
    assert!(
        found.iter().all(|p| p.starts_with("slide:charts/")),
        "{found:#?}"
    );
    assert!(!found.is_empty());
}

#[test]
fn the_content_tier_sees_chart_data() {
    let a = built("slides/charts.tsx", "", "");
    let value = built("slides/charts.tsx", "[12, 15, 18, 21]", "[12, 15, 18, 22]");
    assert_eq!(paths(&Tier::Content, &a, &value), ["slide:charts/charts"]);
    let name = built("slides/charts.tsx", "name: \"제품 B\"", "name: \"제품 C\"");
    assert_eq!(paths(&Tier::Content, &a, &name), ["slide:charts/charts"]);
    let category = built("slides/charts.tsx", "\"해외\"", "\"국외\"");
    assert_eq!(
        paths(&Tier::Content, &a, &category),
        ["slide:charts/charts"]
    );
}
