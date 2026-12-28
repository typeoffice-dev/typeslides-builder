use typecore_model::relationship::{MOST_ADDRESS_BYTES, RelKind};
use typeslides_model::deck::Slide;

use super::*;

fn link(link: &a::Hyperlink, rels: &[Relationship], deck: &Deck) -> Option<Link> {
    LinkIndex::of(deck).link(link, rels)
}

fn hyperlink(r_id: Option<&str>, action: Option<&str>) -> a::Hyperlink {
    a::Hyperlink {
        r_id: r_id.map(str::to_owned),
        action: action.map(str::to_owned),
        ..a::Hyperlink::default()
    }
}

fn rel(id: &str, target: RelTarget) -> Relationship {
    Relationship {
        id: id.to_owned(),
        kind: RelKind::Hyperlink,
        target,
    }
}

fn deck() -> Deck {
    let slide = |key: &str| Slide {
        key: key.to_owned(),
        ..Slide::default()
    };
    Deck {
        slides: vec![
            Slide::shared(slide("a")),
            Slide::shared(slide("b")),
            Slide::shared(slide("c")),
        ],
        ..Deck::default()
    }
}

/// An address stands in every link that names it, so one no program opens is not carried.
#[test]
fn an_address_longer_than_a_link_takes_goes_nowhere() {
    let target = |bytes: usize| {
        let start = "https://example.com/";
        let address = format!("{start}{}", "a".repeat(bytes - start.len()));
        let rels = [rel("rId1", RelTarget::External(address))];
        link(&hyperlink(Some("rId1"), None), &rels, &deck())
    };
    assert!(matches!(target(MOST_ADDRESS_BYTES), Some(Link::Url(_))));
    assert_eq!(target(MOST_ADDRESS_BYTES + 1), None);
}

#[test]
fn a_presentation_names_its_moves_as_svg_fragments() {
    let three = NonZeroU32::new(3).expect("non-zero");
    let show = |back| Jump::Product {
        kind: CUSTOM_SHOW,
        id: 2,
        back,
    };
    let names = [
        (Jump::Part(three), "slide-3"),
        (Jump::Next, "next-slide"),
        (Jump::Previous, "previous-slide"),
        (Jump::First, "first-slide"),
        (Jump::Last, "last-slide"),
        (Jump::End, "end-show"),
        (Jump::LastViewed, "last-viewed-slide"),
        (show(false), "custom-show-2"),
        (show(true), "custom-show-2-return"),
    ];
    for (jump, name) in names {
        assert_eq!(slide_fragment(&jump).as_deref(), Some(name), "{jump:?}");
    }
}

#[test]
fn a_url_link_keeps_its_url() {
    let rels = [rel(
        "r1",
        RelTarget::External("https://example.com".to_owned()),
    )];
    assert_eq!(
        link(&hyperlink(Some("r1"), None), &rels, &deck()),
        Some(Link::Url("https://example.com".into()))
    );
}

#[test]
fn a_slide_jump_becomes_the_slide_number() {
    let rels = [rel(
        "r2",
        RelTarget::Product(ProductTarget::Unit("c".to_owned())),
    )];
    let jump = hyperlink(Some("r2"), Some("ppaction://hlinksldjump"));
    let three = NonZeroU32::new(3).expect("non-zero");
    assert_eq!(
        link(&jump, &rels, &deck()),
        Some(Link::Internal(Jump::Part(three)))
    );
}

#[test]
fn the_moves_without_a_number_become_their_own_jump() {
    for (word, jump) in [
        ("nextslide", Jump::Next),
        ("previousslide", Jump::Previous),
        ("firstslide", Jump::First),
        ("lastslide", Jump::Last),
        ("endshow", Jump::End),
    ] {
        let action = format!("ppaction://hlinkshowjump?jump={word}");
        assert_eq!(
            link(&hyperlink(None, Some(&action)), &[], &deck()),
            Some(Link::Internal(jump)),
            "{word}"
        );
    }
}

#[test]
fn a_file_link_keeps_its_target_as_a_file() {
    let rels = [rel(
        "r3",
        RelTarget::Asset("../embeddings/report.xlsx".to_owned()),
    )];
    let file = hyperlink(Some("r3"), Some("ppaction://hlinkfile"));
    assert_eq!(
        link(&file, &rels, &deck()),
        Some(Link::File("../embeddings/report.xlsx".into()))
    );
}

#[test]
fn a_custom_show_link_names_its_show_and_whether_it_returns() {
    let back = hyperlink(Some(""), Some("ppaction://customshow?id=3&return=true"));
    assert_eq!(
        link(&back, &[], &deck()),
        Some(Link::Internal(Jump::Product {
            kind: CUSTOM_SHOW,
            id: 3,
            back: true
        }))
    );
    let on = hyperlink(Some(""), Some("ppaction://customshow?id=0"));
    assert_eq!(
        link(&on, &[], &deck()),
        Some(Link::Internal(Jump::Product {
            kind: CUSTOM_SHOW,
            id: 0,
            back: false
        }))
    );
    let broken = hyperlink(None, Some("ppaction://customshow?id=x&return=true"));
    assert_eq!(link(&broken, &[], &deck()), None);
}

#[test]
fn the_last_slide_viewed_is_a_show_move() {
    let last = hyperlink(
        Some(""),
        Some("ppaction://hlinkshowjump?jump=lastslideviewed"),
    );
    assert_eq!(
        link(&last, &[], &deck()),
        Some(Link::Internal(Jump::LastViewed))
    );
}

#[test]
fn a_program_never_becomes_a_url() {
    let rels = [rel(
        "r5",
        RelTarget::External("file:///Applications/Calculator.app".to_owned()),
    )];
    let program = hyperlink(Some("r5"), Some("ppaction://program"));
    assert_eq!(
        link(&program, &rels, &deck()),
        Some(Link::Run(Run::Program(
            "file:///Applications/Calculator.app".into()
        )))
    );
}

#[test]
fn a_macro_and_an_ole_verb_are_actions_to_run() {
    let make = |action: &str| hyperlink(Some(""), Some(action));
    assert_eq!(
        link(&make("ppaction://macro?name=Module1.Show"), &[], &deck()),
        Some(Link::Run(Run::Macro("Module1.Show".into())))
    );
    assert_eq!(
        link(&make("ppaction://ole?verb=1"), &[], &deck()),
        Some(Link::Run(Run::OleVerb(1)))
    );
    assert_eq!(link(&make("ppaction://macro?name="), &[], &deck()), None);
}

#[test]
fn another_presentation_keeps_its_path_and_slide() {
    let rels = [rel(
        "r6",
        RelTarget::External("other.pptx#-1,2,".to_owned()),
    )];
    let pres = hyperlink(
        Some("r6"),
        Some("ppaction://hlinkpres?slideindex=2&slidetitle=Results"),
    );
    assert_eq!(
        link(&pres, &rels, &deck()),
        Some(Link::Document {
            path: "other.pptx".into(),
            part: NonZeroU32::new(2),
        })
    );
}

#[test]
fn a_relationship_names_the_slide_whatever_the_query_says() {
    let rels = [rel(
        "r2",
        RelTarget::Product(ProductTarget::Unit("c".to_owned())),
    )];
    let three = NonZeroU32::new(3).expect("non-zero");
    for action in [
        "ppaction://hlinksldjump?num=1",
        "ppaction://hlinksldjump?sid=256&cid=0",
        "ppaction://hlinksldjump?num=2&sid=257&cid=4",
    ] {
        assert_eq!(
            link(&hyperlink(Some("r2"), Some(action)), &rels, &deck()),
            Some(Link::Internal(Jump::Part(three))),
            "{action}"
        );
    }
}

#[test]
fn a_slide_jump_by_number_needs_no_relationship() {
    let jump = |n: &str| hyperlink(Some(""), Some(&format!("ppaction://hlinksldjump?num={n}")));
    let two = NonZeroU32::new(2).expect("non-zero");
    assert_eq!(
        link(&jump("2"), &[], &deck()),
        Some(Link::Internal(Jump::Part(two)))
    );
    assert_eq!(link(&jump("4"), &[], &deck()), None);
    assert_eq!(link(&jump("0"), &[], &deck()), None);
    assert_eq!(link(&jump("x"), &[], &deck()), None);
}

#[test]
fn a_link_to_nothing_the_deck_holds_goes_nowhere() {
    let rels = [rel(
        "r4",
        RelTarget::Product(ProductTarget::Unit("missing".to_owned())),
    )];
    assert_eq!(link(&hyperlink(Some("r4"), None), &rels, &deck()), None);
    assert_eq!(link(&hyperlink(Some("r9"), None), &rels, &deck()), None);
    assert_eq!(link(&hyperlink(None, None), &[], &deck()), None);
}

fn url(id: &str, url: &str) -> Relationship {
    rel(id, RelTarget::External(url.to_owned()))
}

fn unit(id: &str, key: &str) -> Relationship {
    rel(id, RelTarget::Product(ProductTarget::Unit(key.to_owned())))
}

#[test]
fn the_first_of_two_relationships_with_one_id_is_followed() {
    let rels = [
        url("r9", "https://nine.example"),
        url("r1", ""),
        url("r5", "https://five.example"),
        url("r1", "https://one.example"),
        unit("r5", "a"),
        url("", "https://empty.example"),
    ];
    let deck = deck();
    let index = LinkIndex::of(&deck);
    let to = |id: Option<&str>| index.link(&hyperlink(id, None), &rels);
    let web = |url: &str| Some(Link::Url(url.into()));
    for _ in 0..=LINKS_WALKED {
        assert_eq!(to(Some("r9")), web("https://nine.example"));
        assert_eq!(to(Some("r5")), web("https://five.example"));
        assert_eq!(to(Some("r1")), None, "the first of them states no address");
        assert_eq!(to(Some("")), web("https://empty.example"));
        for id in ["r", "r2", "r99", "R9", "s"] {
            assert_eq!(to(Some(id)), None, "no relationship is {id}");
        }
        assert_eq!(to(None), None);
    }
}

#[test]
fn an_id_is_looked_for_in_the_list_it_is_asked_of() {
    let deck = deck();
    let index = LinkIndex::of(&deck);
    let lists = [
        vec![url("r1", "https://slide.example")],
        vec![url("r1", "https://layout.example"), unit("r2", "b")],
        Vec::new(),
    ];
    let jump = hyperlink(Some("r2"), Some("ppaction://hlinksldjump?num=1"));
    let of = |list: usize| {
        [&hyperlink(Some("r1"), None), &jump].map(|stated| index.link(stated, &lists[list]))
    };
    let web = |url: &str| Some(Link::Url(url.into()));
    let slide = |n| Some(Link::Internal(Jump::Part(NonZeroU32::new(n)?)));
    for _ in 0..=LINKS_WALKED {
        assert_eq!(of(0), [web("https://slide.example"), slide(1)]);
        assert_eq!(of(1), [web("https://layout.example"), slide(2)]);
        assert_eq!(of(2), [None, slide(1)]);
    }
}

#[test]
fn a_key_two_slides_have_names_the_first_of_them() {
    let mut deck = deck();
    let again = deck.slides[1].clone();
    deck.slides.push(again);
    let index = LinkIndex::of(&deck);
    let rels = [
        unit("a", "a"),
        unit("b", "b"),
        unit("c", "c"),
        unit("d", "d"),
    ];
    let slide = |n| Some(Link::Internal(Jump::Part(NonZeroU32::new(n)?)));
    for _ in 0..=LINKS_WALKED {
        let numbers = ["a", "b", "c", "d"].map(|id| index.link(&hyperlink(Some(id), None), &rels));
        assert_eq!(numbers, [slide(1), slide(2), slide(3), None]);
    }
}

#[test]
fn an_address_that_runs_code_is_answered_as_it_is_stated() {
    let rels = [url("r1", "javascript:alert(1)")];
    let deck = deck();
    let to = link(&hyperlink(Some("r1"), None), &rels, &deck);
    assert_eq!(to, Some(Link::Url("javascript:alert(1)".into())));
}

/// Links that name one relationship share the text of its address, whichever of them asks first and
/// however many ask, and one with the same address of its own has its own.
#[test]
fn links_through_one_relationship_share_its_address() {
    let rels = [
        url("r1", "https://example.com/#top"),
        url("r2", "https://example.com/#top"),
    ];
    let deck = deck();
    let index = LinkIndex::of(&deck);
    let web = |id: &str| match index.link(&hyperlink(Some(id), None), &rels) {
        Some(Link::Url(address)) => address,
        other => panic!("an address, not {other:?}"),
    };
    let first = web("r1");
    for _ in 0..=LINKS_WALKED {
        assert_eq!(web("r1").as_ptr(), first.as_ptr());
        assert_ne!(web("r2").as_ptr(), first.as_ptr());
    }
    let shown = hyperlink(Some("r1"), Some("ppaction://hlinkpres?slideindex=1"));
    let Some(Link::Document { path, .. }) = index.link(&shown, &rels) else {
        panic!("another presentation");
    };
    assert_eq!(path.as_str(), "https://example.com/");
    assert_eq!(web("r1").as_str(), "https://example.com/#top");
}
