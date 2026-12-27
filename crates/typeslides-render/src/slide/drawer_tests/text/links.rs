//! Words that link: a press on them (`a:hlinkClick`) and the pointer coming onto them
//! (`a:hlinkMouseOver`).

use std::hint::black_box;
use std::time::{Duration, Instant};

use typecore_draw::{Jump, Link};
use typecore_model::relationship::{ProductTarget, RelKind, RelTarget, Relationship};
use typeslides_model::deck::{Deck, Slide};

use super::{Fonts, para, runs, text_shape};
use crate::slide::render_slide;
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
            (Some(Link::Url(site.to_owned())), None),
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

/// A slide showing `shape`, with `count` relationships to slides of the deck, which holds `count`
/// slides beside it. Two more are named: `last` leads to the last of them, `gone` to a slide the
/// deck does not hold.
fn linked_deck(shape: &str, count: usize) -> Deck {
    let to = |id: String, key: usize| Relationship {
        id,
        kind: RelKind::Hyperlink,
        target: RelTarget::Product(ProductTarget::Unit(format!("other {key}"))),
    };
    let mut slide_rels: Vec<Relationship> = (1..count).map(|n| to(format!("rId{n}"), n)).collect();
    slide_rels.push(to("gone".to_owned(), 0));
    slide_rels.push(to("last".to_owned(), count));
    let mut deck = Fixture {
        slide: shape.to_owned(),
        slide_rels,
        ..Fixture::default()
    }
    .deck();
    deck.slides.extend((1..=count).map(|n| {
        Slide::shared(Slide {
            key: format!("other {n}"),
            ..Slide::default()
        })
    }));
    deck
}

/// A slide showing `shape` with a thousand times the relationships and slides takes the time of
/// going through them a few times more, not once for each of its hundreds of runs or letters.
fn assert_read_once(shape: &str) {
    let [few, many] = least_times(&linked_deck(shape, 50), &linked_deck(shape, 50_000));
    assert!(
        many < few * 8,
        "{many:?} with a thousand times the relationships and slides after {few:?}"
    );
}

#[test]
fn runs_that_link_do_not_each_read_the_relationships_and_the_slides_again() {
    let words = para(r#"><a:hlinkClick r:id="last"/>"#, "to").repeat(400);
    assert_read_once(&text_shape("rect", "", &words));
}

#[test]
fn letters_on_a_path_whose_link_leads_nowhere_do_not_each_read_the_relationships_again() {
    let words = para(r#"><a:hlinkClick r:id="gone"/>"#, &"letter".repeat(120));
    let warped =
        r#"<a:bodyPr><a:prstTxWarp prst="textArchUp"><a:avLst/></a:prstTxWarp></a:bodyPr>"#;
    assert_read_once(&text_shape("rect", "", &words).replace("<a:bodyPr />", warped));
}
