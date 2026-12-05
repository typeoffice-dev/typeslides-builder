//! The charts and tag lists a deck reads are numbered in the order their parts' XML names
//! them, not in the order of the relationships parts, which the package writer does not
//! keep: a deck read back from what it writes writes the same package.

use std::path::Path;

use typecore_model::relationship::{ProductTarget, RelKind, RelTarget};
use typeslides_model::deck::{Deck, TAGS_RELATIONSHIP};
use typeslides_pptx::{assemble, disassemble, read, write};

fn deck(relative: &str) -> Deck {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    disassemble(&read(&std::fs::read(path).unwrap()).unwrap())
        .unwrap()
        .deck
}

fn written(deck: &Deck) -> Vec<u8> {
    write(&assemble(deck).unwrap()).unwrap()
}

/// The indexes of the targets of `kind` among `rels`, in the order of `ids`.
fn targets(deck_rels: &[typecore_model::relationship::Relationship], ids: &[&str]) -> Vec<usize> {
    ids.iter()
        .filter_map(|id| deck_rels.iter().find(|r| r.id == *id))
        .filter_map(|r| match (r.kind, &r.target) {
            (RelKind::Chart, RelTarget::Chart(i))
            | (TAGS_RELATIONSHIP, RelTarget::Product(ProductTarget::Part(i))) => Some(*i),
            _ => None,
        })
        .collect()
}

/// Shapecrawler's `005-chart` relates its two charts in its slide's relationships part
/// after each other in the opposite order to its shape tree; the deck numbers them as the
/// shape tree shows them.
#[test]
fn charts_are_numbered_in_the_order_the_slide_shows_them() {
    let deck = deck("../../testing/corpus/decks/shapecrawler/005-chart.pptx");
    let slide = &deck.slides[0];
    let xml = typecore_ooxml::write_fragment(&slide.slide, "p:sld");
    let ids: Vec<&str> = xml
        .split("<c:chart ")
        .skip(1)
        .filter_map(|t| t.split("r:id=\"").nth(1)?.split('"').next())
        .collect();
    assert_eq!(ids.len(), 2, "{xml}");
    assert_eq!(targets(&slide.rels, &ids), vec![0, 1]);
    let first = written(&deck);
    let again = disassemble(&read(&first).unwrap()).unwrap().deck;
    assert_eq!(written(&again), first);
}

/// Shapecrawler's `004-chart` relates a layout's five tag lists in its relationships part
/// in an order of their own; the deck numbers them as the layout's shape tree names them.
#[test]
fn tag_lists_are_numbered_in_the_order_their_part_names_them() {
    let deck = deck("../../testing/corpus/decks/shapecrawler/004-chart.pptx");
    let layout = &deck.masters[0].layouts[0];
    let xml = typecore_ooxml::write_fragment(&layout.layout, "p:sldLayout");
    let ids: Vec<&str> = xml
        .split("<p:tags ")
        .skip(1)
        .filter_map(|t| t.split("r:id=\"").nth(1)?.split('"').next())
        .collect();
    assert_eq!(ids.len(), 5, "{xml}");
    let order = targets(&layout.rels, &ids);
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    let first = written(&deck);
    let again = disassemble(&read(&first).unwrap()).unwrap().deck;
    assert_eq!(written(&again), first);
}
