//! A deck brought back from a file saved elsewhere, its slides standing in another order than
//! their part names count: what names a slide follows it to the key the deck has for it.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typecore_model::schema::a;
use typeslides_doc::{
    DeckModel, ENTRY, ImportOptions, build, deck_diff, import_against, import_pptx,
};
use typeslides_model::deck::{Deck, PreservedPart, SLIDE_RELATIONSHIP};
use typeslides_model::schema::p;
use typeslides_pptx::{assemble, disassemble, read, write};

const DECK: &str = "../../testing/corpus/decks/powerpoint/comments-modern.pptx";
const KEPT: &str = "ppt/kept/part1.xml";

/// [`DECK`], whose first slide has a comment that links the second slide, whose outline view lists
/// the second slide, and whose second slide relates a part the model does not know.
fn source() -> Deck {
    let bytes = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(DECK)).unwrap();
    let mut deck = disassemble(&read(&bytes).unwrap()).unwrap().deck;
    let second = deck.slides[1].key.clone();
    let to_second = |id: &str| Relationship {
        id: id.into(),
        kind: SLIDE_RELATIONSHIP,
        target: RelTarget::Product(ProductTarget::Unit(second.clone())),
    };

    let first = Arc::make_mut(&mut deck.slides[0]);
    first.comment_rels.push(to_second("rId1"));
    let words = first.comments[0].tx_body.as_deref_mut().expect("words");
    let mut runs = words.p.iter_mut().flat_map(|p| &mut p.choice);
    let run = runs.find_map(|child| match child {
        a::TextParagraphChoiceChoice::R(run) => Some(run),
        _ => None,
    });
    let properties = &mut run.expect("a run").r_pr;
    properties.get_or_insert_default().hlink_click = Some(Box::new(a::Hyperlink {
        r_id: Some("rId1".into()),
        action: Some("ppaction://hlinksldjump".into()),
        ..a::Hyperlink::default()
    }));

    let view = deck.view_properties.as_mut().expect("the views");
    let slides = view.slide_view_pr.iter().flat_map(|v| &v.c_sld_view_pr);
    let common = slides.flat_map(|v| &v.c_view_pr).next().cloned();
    view.outline_view_pr = Some(Box::new(p::OutlineViewProperties {
        c_view_pr: common,
        sld_lst: Some(Box::new(p::OutlineViewSlideList {
            sld: vec![p::OutlineViewSlideEntry {
                r_id: Some("rId1".into()),
                ..Default::default()
            }],
            ..Default::default()
        })),
        ..Default::default()
    }));
    deck.view_properties_rels = vec![to_second("rId1")];

    deck.assets.insert(KEPT.into(), b"<kept/>".to_vec());
    deck.preserved_parts.push(PreservedPart {
        from: format!("slide:{second}"),
        id: "rIdX1".into(),
        rel_type: "http://example.com/relationships/kept".into(),
        name: KEPT.into(),
        content_type: "application/xml".into(),
        rels: Vec::new(),
    });
    deck
}

/// The key of the slide `rels` lead to, their one relationship to a slide.
fn led_to(rels: &[Relationship]) -> &str {
    let mut slides = rels.iter().filter_map(|rel| match &rel.target {
        RelTarget::Product(ProductTarget::Unit(key)) => Some(key.as_str()),
        _ => None,
    });
    let key = slides.next().expect("a slide");
    assert_eq!(slides.next(), None);
    key
}

#[test]
fn what_names_a_slide_follows_it_to_the_key_the_deck_has_for_it() {
    let mut files = import_pptx(&write(&assemble(&source()).unwrap()).unwrap())
        .unwrap()
        .files;
    // The deck puts its second slide first, so the file it is exported to names their parts the
    // other way round than their keys.
    let entry = String::from_utf8(files[ENTRY].clone()).unwrap();
    let slides = "    {slide_slide1}\n    {slide_slide2}\n";
    assert_eq!(entry.matches(slides).count(), 1, "{entry}");
    let moved = entry.replace(slides, "    {slide_slide2}\n    {slide_slide1}\n");
    files.insert(ENTRY.into(), moved.into_bytes());
    let now = build(&files, ENTRY, None).unwrap();
    let returned = write(&assemble(&DeckModel::of(&now).deck).unwrap()).unwrap();

    let options = ImportOptions::default();
    let back = import_against(&returned, &now, &options).unwrap();
    for lines in [&back.findings, &back.dropped, &back.problems] {
        assert_eq!(*lines, [""; 0]);
    }
    let back = build(&back.files, ENTRY, None).unwrap();
    let deck = &DeckModel::of(&back).deck;
    let keys: Vec<&str> = deck.slides.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["slide2", "slide1"]);
    assert_eq!(led_to(&deck.slides[1].comment_rels), "slide2");
    assert_eq!(led_to(&deck.view_properties_rels), "slide2");
    let kept = deck.preserved_parts.iter().find(|part| part.name == KEPT);
    assert_eq!(kept.expect("the part").from, "slide:slide2");
    assert_eq!(deck_diff(&now, &back).slides, []);
    let again = write(&assemble(deck).unwrap()).unwrap();
    assert_eq!(
        disassemble(&read(&again).unwrap()).unwrap().dropped,
        [""; 0]
    );
}
