//! Words that link: a press on them (`a:hlinkClick`) and the pointer coming onto them
//! (`a:hlinkMouseOver`).

use std::hint::black_box;
use std::time::{Duration, Instant};

use typecore_draw::{Item, Jump, Link};
use typecore_model::relationship::{ProductTarget, RelKind, RelTarget, Relationship};
use typeslides_model::deck::{Deck, Slide};

use super::{Fonts, all, para, runs, text_shape};
use crate::slide::{Rendered, render_slide};
use crate::test_support::Fixture;

/// The links of the runs of a slide whose words are `paragraphs`, its relationships `rels` naming
/// addresses.
fn links(
    geometry: &str,
    body_pr: &str,
    paragraphs: &str,
    rels: &[(&str, &str)],
) -> Vec<(Option<Link>, Option<Link>)> {
    let fixture = Fixture {
        slide: text_shape(geometry, body_pr, paragraphs),
        slide_rels: rels
            .iter()
            .map(|(id, url)| Relationship {
                id: (*id).to_owned(),
                kind: RelKind::Hyperlink,
                target: RelTarget::External((*url).to_owned()),
            })
            .collect(),
        ..Fixture::default()
    };
    let drawn = render_slide(&fixture.deck(), 0, &Fonts::new().options()).expect("a slide");
    runs(&drawn)
        .into_iter()
        .map(|r| (r.link.clone(), r.hover.clone()))
        .collect()
}

#[test]
fn linked_words_carry_their_links_and_the_words_beside_them_none() {
    let words = [
        para(r#"><a:hlinkClick r:id="rId1"/>"#, "site"),
        para(
            r#"><a:hlinkMouseOver r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/>"#,
            "next",
        ),
        para(">", "plain"),
    ];
    let site = "https://example.com/?a=1&b=2";
    assert_eq!(
        links("rect", "", &words.concat(), &[("rId1", site)]),
        [
            (Some(Link::Url(site.into())), None),
            (None, Some(Link::Internal(Jump::Next))),
            (None, None),
        ]
    );
}

/// An address that runs code is no link of the drawing: the words are drawn as they are, and a
/// file written of the drawing holds none.
#[test]
fn words_that_link_to_code_are_drawn_without_a_link() {
    for url in [
        "javascript:alert(1)",
        " JavaScript:alert(1)",
        "vbscript:x",
        "data:text/html,<script>alert(1)</script>",
    ] {
        let words = para(r#"><a:hlinkClick r:id="rId1"/>"#, "site");
        assert_eq!(
            links("rect", "", &words, &[("rId1", url)]),
            [(None, None)],
            "{url}"
        );
    }
}

/// Words whose link names a relationship the slide does not hold are drawn underlined, as those of
/// any link, and lead nowhere.
#[test]
fn words_whose_relationship_is_missing_are_drawn_and_lead_nowhere() {
    let drawn = |link: &str| {
        let fixture = Fixture {
            slide: text_shape("rect", "", &para(link, "site")),
            ..Fixture::default()
        };
        render_slide(&fixture.deck(), 0, &Fonts::new().options()).expect("a slide")
    };
    let lines = |drawn: &Rendered| {
        let paths = all(drawn);
        paths
            .iter()
            .filter(|(_, i)| matches!(i, Item::Path(_)))
            .count()
    };
    let plain = drawn(">");
    for link in [
        r#"><a:hlinkClick r:id="rId9"/>"#,
        r#"><a:hlinkMouseOver r:id="rId9"/>"#,
    ] {
        let linked = drawn(link);
        let words = runs(&linked);
        assert_eq!(words.len(), runs(&plain).len(), "{link}");
        assert!(
            words.iter().all(|r| r.link.is_none() && r.hover.is_none()),
            "{link}"
        );
        assert_eq!(lines(&linked), lines(&plain) + 1, "{link}");
    }
}

/// The least time of all rounds a drawing of the first slide of `few` and of `many` takes: a busy
/// machine only adds to a time.
fn least_times(few: &Deck, many: &Deck) -> [Duration; 2] {
    let fonts = Fonts::new();
    let time = |deck: &Deck| {
        let at = Instant::now();
        black_box(render_slide(deck, 0, &fonts.options()).expect("a slide"));
        at.elapsed()
    };
    let mut least = [Duration::MAX; 2];
    for _ in 0..5 {
        least = [least[0].min(time(few)), least[1].min(time(many))];
    }
    least
}

/// A slide showing `shape`, with `rels` relationships to slides of the deck, which holds `slides`
/// slides beside it. Two more are named: `last` leads to the last of them, `gone` to a slide the
/// deck does not hold.
fn linked_deck(shape: &str, rels: usize, slides: usize) -> Deck {
    let to = |id: String, key: usize| Relationship {
        id,
        kind: RelKind::Hyperlink,
        target: RelTarget::Product(ProductTarget::Unit(format!("other {key}"))),
    };
    let mut slide_rels: Vec<Relationship> = (1..=rels).map(|n| to(format!("rId{n}"), n)).collect();
    slide_rels.push(to("gone".to_owned(), 0));
    slide_rels.push(to("last".to_owned(), slides));
    let mut deck = Fixture {
        slide: shape.to_owned(),
        slide_rels,
        ..Fixture::default()
    }
    .deck();
    deck.slides.extend((1..=slides).map(|n| {
        Slide::shared(Slide {
            key: format!("other {n}"),
            ..Slide::default()
        })
    }));
    deck
}

/// The first slide of `many`, which holds a thousand times what `few` does of one list, takes the
/// time of going through that list a few times more, not once for each of the hundreds of runs or
/// letters.
fn assert_read_once(few: &Deck, many: &Deck) {
    let [few, many] = least_times(few, many);
    assert!(
        many < few * 6,
        "{many:?} with a thousand times as many after {few:?}"
    );
}

#[test]
fn runs_that_link_do_not_each_read_the_slides_again() {
    let words = para(r#"><a:hlinkClick r:id="last"/>"#, "to").repeat(800);
    let shape = text_shape("rect", "", &words);
    assert_read_once(
        &linked_deck(&shape, 50, 50),
        &linked_deck(&shape, 50, 50_000),
    );
}

#[test]
fn letters_on_a_path_whose_link_leads_nowhere_do_not_each_read_the_relationships_again() {
    let words = para(r#"><a:hlinkClick r:id="gone"/>"#, &"letter".repeat(200));
    let warped =
        r#"<a:bodyPr><a:prstTxWarp prst="textArchUp"><a:avLst/></a:prstTxWarp></a:bodyPr>"#;
    let shape = text_shape("rect", "", &words).replace("<a:bodyPr />", warped);
    assert_read_once(
        &linked_deck(&shape, 50, 50),
        &linked_deck(&shape, 50_000, 50),
    );
}
