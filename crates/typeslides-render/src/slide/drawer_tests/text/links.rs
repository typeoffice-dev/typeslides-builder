//! Words that link: a press on them (`a:hlinkClick`) and the pointer coming onto them
//! (`a:hlinkMouseOver`).

use typecore_draw::{Jump, Link};
use typecore_model::relationship::{RelKind, RelTarget, Relationship};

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
