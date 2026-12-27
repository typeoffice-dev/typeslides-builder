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
use std::ptr;

use typecore_draw::{Address, Jump, Link, Run};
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
        return (!name.is_empty()).then(|| Run::Macro(name.into()));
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

/// How much of a relationship's target an address is.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Extent {
    Whole,
    /// What stands before the first `#`.
    BeforeHash,
}

/// Where the links of a deck go, for one drawing of it. From the link after [`LINKS_WALKED`] on, the
/// relationships of each part whose links are asked for are put in the order of their ids once, and
/// the slides are read into a map by key once, so that what a drawing's links cost does not grow
/// with their number times the relationships and the slides. The address a relationship names is made
/// once, and all the links that name it share its text.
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
    /// The addresses made so far, by the place of the relationship that names each.
    addresses: RefCell<HashMap<(*const Relationship, Extent), Address>>,
}

impl<'d> LinkIndex<'d> {
    pub(crate) fn of(deck: &'d Deck) -> Self {
        Self {
            deck,
            asked: Cell::new(0),
            slides: OnceCell::new(),
            rels: RefCell::default(),
            addresses: RefCell::default(),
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

    /// The address `target`, the target of `rel`, is to that extent; `None` for an empty one.
    fn address(&self, rel: &Relationship, target: &str, extent: Extent) -> Option<Address> {
        let mut made = self.addresses.borrow_mut();
        let address = made.entry((ptr::from_ref(rel), extent)).or_insert_with(|| {
            Address::from(match extent {
                Extent::Whole => target,
                Extent::BeforeHash => target.split('#').next().unwrap_or_default(),
            })
        });
        (!address.is_empty()).then(|| address.clone())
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
                let whole = || self.address(rel, url, Extent::Whole);
                Some(if action == "ppaction://program" {
                    Link::Run(Run::Program(whole()?))
                } else if action == "ppaction://hlinkfile" {
                    Link::File(whole()?)
                } else if action.starts_with("ppaction://hlinkpres") {
                    let slide = query(action, "slideindex")
                        .and_then(|n| n.trim().parse::<u32>().ok())
                        .and_then(NonZeroU32::new);
                    // PowerPoint writes the slide after the path too (`other.pptx#-1,2,`): the
                    // file is the part before it.
                    let path = self.address(rel, url, Extent::BeforeHash)?;
                    Link::Document { path, part: slide }
                } else {
                    Link::Url(whole()?)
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
mod tests;
