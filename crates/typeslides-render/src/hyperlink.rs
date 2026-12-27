//! Where a click goes: an `a:hlinkClick` resolved into a display list link.
//!
//! A link that opens a URL keeps it. A link that moves the show carries no
//! usable URL: `a:hlinkClick @action="ppaction://hlinksldjump"` names its
//! target as a slide of the deck, which is turned into the slide's own
//! number here, once, so a backend writes where the link goes without
//! reading the deck (SlideGlance 1's `hyperlink.rs`). A slide is the
//! deck's build unit ([`Jump::Part`]), and a custom show is a move only
//! the show runs ([`Jump::Product`] of kind [`CUSTOM_SHOW`]).
//! [`slide_fragment`] is how a presentation names these moves in an SVG
//! document. The other
//! `ppaction://` actions are told apart here too: a custom show and the
//! last slide viewed are show moves; a file and another presentation are
//! opened; a program, a macro and an OLE verb are actions a viewer never
//! runs, so they never become a URL.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::num::NonZeroU32;

use typecore_draw::{Jump, Link, Run};
use typecore_model::relationship::{ProductTarget, RelTarget, Relationship};
use typecore_model::schema::a;
use typeslides_model::deck::Deck;

/// The kind of [`Jump::Product`] a custom show is
/// (`ppaction://customshow?id=..`).
pub const CUSTOM_SHOW: &str = "custom-show";

/// The fragment an SVG document names a presentation's move by: the slide's
/// number, a step through the show, a custom show.
#[must_use]
pub fn slide_fragment(jump: &Jump) -> Option<String> {
    Some(match jump {
        Jump::Part(n) => format!("slide-{n}"),
        Jump::Next => "next-slide".to_owned(),
        Jump::Previous => "previous-slide".to_owned(),
        Jump::First => "first-slide".to_owned(),
        Jump::Last => "last-slide".to_owned(),
        Jump::End => "end-show".to_owned(),
        Jump::LastViewed => "last-viewed-slide".to_owned(),
        Jump::Product {
            id, back: false, ..
        } => format!("custom-show-{id}"),
        Jump::Product { id, back: true, .. } => format!("custom-show-{id}-return"),
    })
}

/// The show jumps `ppaction://hlinkshowjump?jump=` names.
fn show_jump(action: &str) -> Option<Jump> {
    let jump = action.strip_prefix("ppaction://hlinkshowjump?jump=")?;
    Some(match jump {
        "nextslide" => Jump::Next,
        "previousslide" => Jump::Previous,
        "firstslide" => Jump::First,
        "lastslide" => Jump::Last,
        "endshow" => Jump::End,
        "lastslideviewed" => Jump::LastViewed,
        _ => return None,
    })
}

/// The value of `key` in the query of `action` (`name=value` pairs joined by `&`).
fn query<'a>(action: &'a str, key: &str) -> Option<&'a str> {
    let (_, query) = action.split_once('?')?;
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find_map(|(k, v)| (k == key).then_some(v))
}

/// The custom show `ppaction://customshow?id=..&return=..` names.
fn custom_show(action: &str) -> Option<Jump> {
    action.strip_prefix("ppaction://customshow?")?;
    let id = query(action, "id")?.trim().parse::<u32>().ok()?;
    let back = matches!(query(action, "return"), Some("true" | "1"));
    Some(Jump::Product {
        kind: CUSTOM_SHOW,
        id,
        back,
    })
}

/// The slide `ppaction://hlinksldjump?num=<n>` names by its 1-based number, when no relationship
/// names it: PowerPoint 16.114 writes this form, with an empty `r:id`, for a slide jump it copies
/// out of its deck (`testing/powerpoint-probes/clipboard`: a link to the first slide wrote
/// `num=1`). A deck holding
/// it is one PowerPoint asks to repair. With a relationship, the relationship names the slide and
/// the query (`num`, `sid`, `cid`) is not read, as PowerPoint does (`show-links` probe). `None` for
/// a number the deck holds no slide at.
fn slide_number(action: &str, deck: &Deck) -> Option<Link> {
    action.strip_prefix("ppaction://hlinksldjump?")?;
    let n = query(action, "num")?.trim().parse::<u32>().ok()?;
    let n = NonZeroU32::new(n)?;
    (n.get() as usize <= deck.slides.len()).then_some(Link::Internal(Jump::Part(n)))
}

/// The action `action` names without a relationship: a macro or an OLE verb.
fn run(action: &str) -> Option<Run> {
    if action.starts_with("ppaction://macro?") {
        let name = query(action, "name")?;
        return (!name.is_empty()).then(|| Run::Macro(name.to_owned()));
    }
    if action.starts_with("ppaction://ole?") {
        return query(action, "verb")?.trim().parse().ok().map(Run::OleVerb);
    }
    None
}

/// The links of a drawing whose relationship and slide are looked for by going through the lists:
/// for so few, that costs less than putting the lists in order does.
const LINKS_WALKED: usize = 16;

/// A list of relationships by where it stands and its length.
type ListAt = (*const Relationship, usize);

/// Where the links of a deck go, for one drawing of it. From the link after [`LINKS_WALKED`] on, the
/// relationships of each part whose links are asked for are put in the order of their ids once, and
/// the slides are read into a map by key once, so that what a drawing's links cost does not grow
/// with their number times the relationships and the slides.
pub(crate) struct LinkIndex<'d> {
    deck: &'d Deck,
    /// The links asked for so far that name a relationship.
    asked: Cell<usize>,
    /// The number of each slide by its key, the first of two with one key.
    slides: OnceCell<HashMap<&'d str, NonZeroU32>>,
    /// The places of a list's relationships in the order of their ids, those with one id in the
    /// order they stand in. The lists asked about are the deck's own, which stands unchanged as
    /// long as it is borrowed here, so no other list comes to stand in the place of one.
    rels: RefCell<HashMap<ListAt, Vec<usize>>>,
}

impl<'d> LinkIndex<'d> {
    pub(crate) fn of(deck: &'d Deck) -> Self {
        Self {
            deck,
            asked: Cell::new(0),
            slides: OnceCell::new(),
            rels: RefCell::default(),
        }
    }

    /// Whether the links asked for so far are few enough to go through the lists for each.
    fn walks(&self) -> bool {
        self.asked.get() <= LINKS_WALKED
    }

    /// The first relationship of `rels` whose id is `id`.
    fn relationship<'r>(&self, rels: &'r [Relationship], id: &str) -> Option<&'r Relationship> {
        self.asked.set(self.asked.get().saturating_add(1));
        if self.walks() {
            return rels.iter().find(|rel| rel.id == id);
        }
        let mut lists = self.rels.borrow_mut();
        let by_id = lists.entry((rels.as_ptr(), rels.len())).or_insert_with(|| {
            let mut places: Vec<usize> = (0..rels.len()).collect();
            places.sort_by(|a, b| rels[*a].id.cmp(&rels[*b].id));
            places
        });
        let first = by_id.partition_point(|place| rels[*place].id.as_str() < id);
        let found = &rels[*by_id.get(first)?];
        (found.id == id).then_some(found)
    }

    /// The number of the first slide whose key is `key`.
    fn slide(&self, key: &str) -> Option<NonZeroU32> {
        let numbered = || (1..).map_while(NonZeroU32::new).zip(&self.deck.slides);
        if self.walks() {
            return numbered().find_map(|(number, slide)| (slide.key == key).then_some(number));
        }
        let slides = self.slides.get_or_init(|| {
            let mut numbers = HashMap::with_capacity(self.deck.slides.len());
            for (number, slide) in numbered() {
                numbers.entry(slide.key.as_str()).or_insert(number);
            }
            numbers
        });
        slides.get(key).copied()
    }

    /// Where `link` goes, its relationship found in `rels`, a list of the deck's; `None` for a
    /// link naming no target the drawing can carry (an action other than a show jump with no
    /// relationship, an empty URL, a slide the deck does not hold).
    pub(crate) fn link(&self, link: &a::Hyperlink, rels: &[Relationship]) -> Option<Link> {
        let action = link.action.as_deref().unwrap_or_default();
        if let Some(jump) = show_jump(action).or_else(|| custom_show(action)) {
            return Some(Link::Internal(jump));
        }
        if let Some(run) = run(action) {
            return Some(Link::Run(run));
        }
        let rel = link
            .r_id
            .as_deref()
            .and_then(|id| self.relationship(rels, id));
        let Some(rel) = rel else {
            return slide_number(action, self.deck);
        };
        match &rel.target {
            RelTarget::Product(ProductTarget::Unit(key)) => {
                Some(Link::Internal(Jump::Part(self.slide(key)?)))
            }
            RelTarget::External(url) | RelTarget::Asset(url) | RelTarget::Internal(url) => {
                if url.is_empty() {
                    return None;
                }
                let url = url.clone();
                Some(if action == "ppaction://program" {
                    Link::Run(Run::Program(url))
                } else if action == "ppaction://hlinkfile" {
                    Link::File(url)
                } else if action.starts_with("ppaction://hlinkpres") {
                    let slide = query(action, "slideindex")
                        .and_then(|n| n.trim().parse::<u32>().ok())
                        .and_then(NonZeroU32::new);
                    // PowerPoint writes the slide after the path too (`other.pptx#-1,2,`): the
                    // file is the part before it.
                    let path = url.split('#').next().unwrap_or_default().to_owned();
                    if path.is_empty() {
                        return None;
                    }
                    Link::Document { path, part: slide }
                } else {
                    Link::Url(url)
                })
            }
            RelTarget::Chart(_)
            | RelTarget::ExtendedChart(_)
            | RelTarget::Workbook
            | RelTarget::Diagram(_)
            | RelTarget::Product(ProductTarget::Part(_)) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use typecore_model::relationship::RelKind;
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
            Some(Link::Url("https://example.com".to_owned()))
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
            Some(Link::File("../embeddings/report.xlsx".to_owned()))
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
                "file:///Applications/Calculator.app".to_owned()
            )))
        );
    }

    #[test]
    fn a_macro_and_an_ole_verb_are_actions_to_run() {
        let make = |action: &str| hyperlink(Some(""), Some(action));
        assert_eq!(
            link(&make("ppaction://macro?name=Module1.Show"), &[], &deck()),
            Some(Link::Run(Run::Macro("Module1.Show".to_owned())))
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
                path: "other.pptx".to_owned(),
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
        let web = |url: &str| Some(Link::Url(url.to_owned()));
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
        let web = |url: &str| Some(Link::Url(url.to_owned()));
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
            let numbers =
                ["a", "b", "c", "d"].map(|id| index.link(&hyperlink(Some(id), None), &rels));
            assert_eq!(numbers, [slide(1), slide(2), slide(3), None]);
        }
    }

    #[test]
    fn an_address_that_runs_code_is_answered_as_it_is_stated() {
        let rels = [url("r1", "javascript:alert(1)")];
        let deck = deck();
        let to = link(&hyperlink(Some("r1"), None), &rels, &deck);
        assert_eq!(to, Some(Link::Url("javascript:alert(1)".to_owned())));
    }
}
