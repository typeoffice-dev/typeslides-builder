use std::hint::black_box;
use std::time::{Duration, Instant};

use typecore_model::relationship::Relationship;
use typeslides_model::deck::SLIDE_RELATIONSHIP;

use super::*;
use crate::tests::{deck, slide_xml};

/// A deck of three slides whose presentation relates `rels`, each
/// an id and the slide it leads to, and lists `shows`, each its id and the relationships it names.
fn listing(rels: &[(String, &str)], shows: &[(Option<i64>, Vec<String>)]) -> Deck {
    let slides: Vec<String> = (0..3).map(|_| slide_xml("", "308080", "", "")).collect();
    let mut deck = deck(&slides);
    let related = rels.iter().map(|(id, slide)| Relationship {
        id: id.clone(),
        kind: SLIDE_RELATIONSHIP,
        target: RelTarget::Product(ProductTarget::Unit(format!("slides/{slide}"))),
    });
    deck.presentation_rels.extend(related);
    let entry = |id: &String| p::SlideRelationshipListEntry {
        r_id: Some(id.clone()),
        ..Default::default()
    };
    let show = |(at, (id, slides)): (usize, &(Option<i64>, Vec<String>))| p::CustomShow {
        name: Some(format!("Show {at}")),
        id: *id,
        sld_lst: Some(Box::new(p::SlideRelationshipList {
            sld: slides.iter().map(entry).collect(),
            ..Default::default()
        })),
        ..Default::default()
    };
    deck.presentation.cust_show_lst = Some(Box::new(p::CustomShowList {
        cust_show: shows.iter().enumerate().map(show).collect(),
        ..Default::default()
    }));
    deck
}

#[test]
fn a_show_lists_the_slides_its_relationships_lead_to() {
    let rel = |id: &str, slide| (id.to_string(), slide);
    let names = |ids: &[&str]| ids.iter().map(ToString::to_string).collect::<Vec<_>>();
    let deck = listing(
        &[
            rel("one", "slide1"),
            rel("three", "slide3"),
            // The first of two relationships with one id counts.
            rel("three", "slide1"),
            rel("gone", "slide9"),
            rel("gone", "slide2"),
        ],
        &[
            (Some(4), names(&["three", "one", "three"])),
            (Some(4), names(&["one"])),
            (Some(5), names(&["gone", "nowhere", "one"])),
            (None, names(&["one"])),
            (Some(-1), names(&["one"])),
            (Some(6), Vec::new()),
        ],
    );
    let named = |at: usize, slides: &[usize]| (format!("Show {at}"), slides.to_vec());
    assert_eq!(
        named_custom_shows(&deck),
        [
            named(0, &[2, 0, 2]),
            named(1, &[0]),
            named(2, &[0]),
            named(5, &[]),
        ]
    );
    // A link names a show by its id: the first one that has it.
    assert_eq!(custom_show(&deck, Some(4)), Some(vec![2, 0, 2]));
    assert_eq!(custom_show(&deck, Some(7)), None);
    assert_eq!(custom_show(&deck, None), None);
}

#[test]
fn a_presentation_without_a_list_has_no_shows() {
    let deck = deck(&[slide_xml("", "308080", "", "")]);
    assert!(named_custom_shows(&deck).is_empty() && custom_shows(&deck, &[], true).is_empty());
    assert_eq!(custom_show(&deck, Some(0)), None);
}

/// Sixteen times the shows and the relationships take about sixteen times the time to read: no
/// show looks through the others or through the relationships.
#[test]
fn the_reading_of_the_shows_grows_with_their_number() {
    let reading = |count: usize| {
        let rels: Vec<_> = (0..count).map(|n| (format!("r{n}"), "slide2")).collect();
        let shows: Vec<_> = (0..count)
            .map(|n| (i64::try_from(n).ok(), vec![format!("r{n}")]))
            .collect();
        let deck = listing(&rels, &shows);
        assert_eq!(named_custom_shows(&deck).len(), count);
        let round = |_| {
            let begun = Instant::now();
            black_box(named_custom_shows(black_box(&deck)));
            begun.elapsed()
        };
        (0..5).map(round).min().unwrap_or(Duration::MAX)
    };
    let (few, many) = (reading(500), reading(8000));
    assert!(many < few * 64, "{few:?} for 500 shows, {many:?} for 8000");
}
