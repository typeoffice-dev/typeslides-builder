//! Element locators (`docs/design/agent-authoring.md`, 「요소 위치 지정자」): one line of text
//! that names a slide or one of its elements so a person can hand it to an agent, and the
//! agent's tools find it again.
//!
//! A deck written in TSX is named by its sources: the file the slide or the element was
//! written in with its line, the slide's key and the element's key (its place in the shape
//! tree where it has none):
//!
//! ```text
//! slides/summary.tsx:7#summary/points  (slide 7, element 2, @85525e49a235)
//! slides/summary.tsx:5#summary  (slide 7, @85525e49a235)
//! ```
//!
//! A deck read from a package is named by what the package keeps while PowerPoint saves it
//! again: the slide's identifier in the slide list and the shape's number, with its name:
//!
//! ```text
//! deck.pptx#sld262/sp1221355161 "Title 1"  (slide 7, @85525e49a235)
//! deck.pptx#sld262  (slide 7, @85525e49a235)
//! ```
//!
//! The parenthesis holds the slide's number, the element's place (from 1, a group's member
//! after a dot) and the first [`HASH_DIGITS`] hex digits of the slide's content hash
//! ([`slide_content_hash`]). [`resolve_in`] finds the slide by its key or identifier, else by
//! the hash, else by the number, and the element by its key or number, else by its name, else
//! by its place, and reports which one matched and whether the slide's content is still what
//! it was.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use sha2::{Digest, Sha256};
use typecore_doc::Built;
use typecore_model::schema::a;
use typecore_registry::sites::Sites;
use typeslides_model::deck::Deck;
use typeslides_model::names::{DefaultName, deck_language};
use typeslides_model::schema::p;

use crate::DeckModel;
use crate::layout::table_of;
use crate::plan::body_text;
use crate::same::{Entry, c_nv_pr, entries_in};

/// How many hex digits of a slide's content hash a locator keeps.
pub const HASH_DIGITS: usize = 12;

/// The work locators did on one thread: the texts read as locators, the locators resolved
/// against a deck and the slide content hashes computed ([`slide_content_hash`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LocatorWork {
    /// Texts read as a locator ([`Locator::from_str`]), the ones that were no locator included.
    pub reads: u64,
    /// Locators resolved ([`resolve_in`]).
    pub resolutions: u64,
    /// Slide content hashes computed.
    pub hashes: u64,
}

thread_local! {
    static WORK: Cell<LocatorWork> = const {
        Cell::new(LocatorWork { reads: 0, resolutions: 0, hashes: 0 })
    };
}

/// The work locators did on the calling thread so far: a caller counts what one paste cost by
/// the difference of two readings. Nothing in the build reads it.
#[must_use]
pub fn locator_work() -> LocatorWork {
    WORK.with(Cell::get)
}

fn count(work: impl FnOnce(&mut LocatorWork)) {
    WORK.with(|cell| {
        let mut now = cell.get();
        work(&mut now);
        cell.set(now);
    });
}

/// Where the deck a locator names was read from.
#[derive(Debug, Clone, Copy)]
pub enum DeckOrigin<'a> {
    /// A deck folder: its sources name the slides and elements.
    Folder,
    /// A package read in the literal form: its file name, as the person has it, and each
    /// slide's identifier in its slide list by the slide's key
    /// ([`crate::Imported::slide_ids`]).
    Package {
        file: &'a str,
        slide_ids: &'a BTreeMap<String, u32>,
    },
}

/// How a locator names its element within the slide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocatorElement {
    /// Its JSX key.
    Key(String),
    /// Its shape number (`p:cNvPr@id`), in a package.
    Shape(u32),
    /// Its place in the shape tree, indices from 0 (written from 1, joined by dots).
    Place(Vec<usize>),
}

/// A slide, or one of its elements, as a locator names it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locator {
    /// The file: the slide's or the element's source file, or the package.
    pub file: Option<String>,
    /// The line of the file the element (or the slide) was written at.
    pub line: Option<u32>,
    /// The slide's key, in a deck folder.
    pub key: Option<String>,
    /// The slide's identifier in the package's slide list.
    pub slide_id: Option<u32>,
    pub element: Option<LocatorElement>,
    /// The element's name (`p:cNvPr@name`), in a package.
    pub name: Option<String>,
    /// The slide's number, from 1.
    pub slide: Option<usize>,
    /// The element's place in the shape tree, indices from 0.
    pub at: Option<Vec<usize>>,
    /// The first [`HASH_DIGITS`] hex digits of the slide's content hash.
    pub hash: Option<String>,
}

/// Which of a locator's fields found the slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlideMatch {
    /// The key or the identifier, and the content hash.
    KeyAndHash,
    /// The content hash: the slide's key or identifier changed, and its content did not.
    Hash,
    /// The key or the identifier; the content changed where the locator states a hash.
    Key,
    /// The number alone.
    Number,
}

impl SlideMatch {
    /// The name `typeslides` writes.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            SlideMatch::KeyAndHash => "key-and-hash",
            SlideMatch::Hash => "hash",
            SlideMatch::Key => "key",
            SlideMatch::Number => "number",
        }
    }
}

/// Which of a locator's fields found the element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementMatch {
    Key,
    Shape,
    Name,
    Place,
}

impl ElementMatch {
    /// The name `typeslides` writes.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ElementMatch::Key => "key",
            ElementMatch::Shape => "shape",
            ElementMatch::Name => "name",
            ElementMatch::Place => "place",
        }
    }
}

/// What a locator found in a build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// The slide, by its index in the deck.
    pub slide: usize,
    pub slide_by: SlideMatch,
    /// Whether the slide's content hash is the one the locator states; `None` for a locator
    /// stating none.
    pub same_content: Option<bool>,
    /// The element's location in the slide's shape tree and the field that found it; `None`
    /// for a locator that names the slide alone.
    pub element: Option<(Vec<usize>, ElementMatch)>,
}

/// Why a locator found nothing, or could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocatorError {
    /// The text is not a locator: the reason.
    Syntax(String),
    /// No slide has the locator's key, identifier or hash, and its number is past the deck.
    NoSlide,
    /// The slide was found and none of its elements matches.
    NoElement { slide: usize },
}

impl fmt::Display for LocatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LocatorError::Syntax(why) => write!(f, "not a locator: {why}"),
            LocatorError::NoSlide => write!(f, "no slide matches the locator"),
            LocatorError::NoElement { slide } => {
                write!(f, "slide {} has no element the locator matches", slide + 1)
            }
        }
    }
}

impl std::error::Error for LocatorError {}

/// The SHA-256 of the slide's own part as the model writes it (`p:sld`), in hex. It depends
/// on nothing outside the slide's part: not its place in the deck, its key, its relationships
/// or any other slide.
#[must_use]
pub fn slide_content_hash(deck: &Deck, slide: usize) -> Option<String> {
    count(|work| work.hashes += 1);
    let xml = typecore_ooxml::write_fragment(&deck.slides.get(slide)?.slide, "p:sld");
    let digest = Sha256::digest(xml.as_bytes());
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

/// The shape-tree location the node key of an element of slide `slide` names: the key of a
/// slide's own element is the slide's key, `/`, and its indices joined by `.`
/// (`typeslides-render`). `None` for a key of another part, such as a master's shape drawn on
/// the slide.
#[must_use]
pub fn key_location(deck: &Deck, slide: usize, node_key: &str) -> Option<Vec<usize>> {
    let rest = node_key.strip_prefix(deck.slides.get(slide)?.key.as_str())?;
    rest.strip_prefix('/')?
        .split('.')
        .map(|i| i.parse().ok())
        .collect()
}

/// [`locate_in`] over a build.
#[must_use]
pub fn locate(
    built: &Built,
    slide: usize,
    location: &[usize],
    origin: &DeckOrigin<'_>,
) -> Option<Locator> {
    let deck_model = DeckModel::of(built);
    locate_in(&deck_model.deck, &built.sites, slide, location, origin)
}

/// The locator of the element at `location` of slide `slide` of `deck`, built with `sites`;
/// of the slide alone for an empty `location`. The work is one pass over the slide's elements
/// and the write of its part, done when a locator is asked for.
#[must_use]
pub fn locate_in(
    deck: &Deck,
    sites: &Sites,
    slide: usize,
    location: &[usize],
    origin: &DeckOrigin<'_>,
) -> Option<Locator> {
    let s = deck.slides.get(slide)?;
    let mut out = Locator {
        slide: Some(slide + 1),
        hash: slide_content_hash(deck, slide).map(|h| h[..HASH_DIGITS].to_string()),
        ..Locator::default()
    };
    match origin {
        DeckOrigin::Folder => {
            out.key = Some(s.key.clone());
            let site = sites.units.get(slide).and_then(|site| site.source.as_ref());
            out.file = site.map(|src| src.file.clone());
            out.line = site.map(|src| src.line);
        }
        DeckOrigin::Package { file, slide_ids } => {
            out.file = Some((*file).to_string());
            out.slide_id = slide_ids.get(&s.key).copied();
        }
    }
    if location.is_empty() {
        return Some(out);
    }
    let all = entries_in(deck, sites, slide);
    let entry = all.iter().find(|e| e.name.location == location)?;
    out.at = Some(location.to_vec());
    match origin {
        DeckOrigin::Folder => {
            if let Some(source) = &entry.name.source {
                out.file = Some(source.file.clone());
                out.line = Some(source.line);
            }
            out.element = Some(match &entry.name.key {
                Some(key) => LocatorElement::Key(key.clone()),
                None => LocatorElement::Place(location.to_vec()),
            });
        }
        DeckOrigin::Package { .. } => {
            let nv = c_nv_pr(entry.element);
            out.name = written_name(deck, entry.element);
            out.element = Some(
                match nv
                    .and_then(|nv| nv.id)
                    .and_then(|id| u32::try_from(id).ok())
                {
                    Some(id) => LocatorElement::Shape(id),
                    None => LocatorElement::Place(location.to_vec()),
                },
            );
        }
    }
    Some(out)
}

/// [`resolve_in`] over a build.
///
/// # Errors
///
/// As [`resolve_in`].
pub fn resolve(
    built: &Built,
    locator: &Locator,
    origin: &DeckOrigin<'_>,
) -> Result<Resolved, LocatorError> {
    let deck_model = DeckModel::of(built);
    resolve_in(&deck_model.deck, &built.sites, locator, origin)
}

/// The name the package writes for `element`: its own, or, for an element without one, the
/// default name the writer gives it in the deck's language.
fn written_name(deck: &Deck, element: &p::GroupShapeChoiceChoice) -> Option<String> {
    match c_nv_pr(element)?.name.as_deref().filter(|n| !n.is_empty()) {
        Some(name) => Some(name.to_string()),
        None => DefaultName::of(element).map(|d| d.text(deck_language(deck))),
    }
}

/// The slide and the element `locator` names in `deck`, built with `sites`.
///
/// The slide is the one with the locator's key (or slide identifier, in a package) and content
/// hash; else the one slide with its hash; else the one with its key or identifier; else its
/// number. The element is the slide's element with the locator's key or shape number; else the
/// one with its name; else at its place.
///
/// # Errors
///
/// [`LocatorError::NoSlide`] or [`LocatorError::NoElement`] when nothing matches.
pub fn resolve_in(
    deck: &Deck,
    sites: &Sites,
    locator: &Locator,
    origin: &DeckOrigin<'_>,
) -> Result<Resolved, LocatorError> {
    count(|work| work.resolutions += 1);
    let n = deck.slides.len();
    let hashes: Vec<Option<String>> = match &locator.hash {
        Some(_) => (0..n).map(|i| slide_content_hash(deck, i)).collect(),
        None => Vec::new(),
    };
    let hash_is = |i: usize| -> Option<bool> {
        let want = locator.hash.as_deref()?;
        Some(
            hashes
                .get(i)
                .and_then(Option::as_deref)
                .is_some_and(|h| h.starts_with(want)),
        )
    };
    let by_key = match (origin, locator.slide_id, &locator.key) {
        (DeckOrigin::Package { slide_ids, .. }, Some(id), _) => deck
            .slides
            .iter()
            .position(|s| slide_ids.get(&s.key) == Some(&id)),
        (_, _, Some(k)) => deck.slides.iter().position(|s| &s.key == k),
        _ => None,
    };
    let by_hash = {
        let mut found = (0..n).filter(|i| hash_is(*i) == Some(true));
        match (found.next(), found.next()) {
            (Some(i), None) => Some(i),
            _ => None,
        }
    };
    let by_number = locator.slide.filter(|s| (1..=n).contains(s)).map(|s| s - 1);
    let (slide, slide_by) = match (by_key, by_hash, by_number) {
        (Some(k), _, _) if hash_is(k) == Some(true) => (k, SlideMatch::KeyAndHash),
        (_, Some(h), _) => (h, SlideMatch::Hash),
        (Some(k), None, _) => (k, SlideMatch::Key),
        (None, None, Some(i)) => (i, SlideMatch::Number),
        (None, None, None) => return Err(LocatorError::NoSlide),
    };
    let same_content = hash_is(slide);
    if locator.element.is_none() && locator.name.is_none() && locator.at.is_none() {
        return Ok(Resolved {
            slide,
            slide_by,
            same_content,
            element: None,
        });
    }
    let all = entries_in(deck, sites, slide);
    let one = |pick: &dyn Fn(&Entry<'_>) -> bool| {
        let mut found = all.iter().filter(|e| pick(e));
        match (found.next(), found.next()) {
            (Some(e), None) => Some(e.name.location.clone()),
            _ => None,
        }
    };
    let exists = |at: &Vec<usize>| all.iter().any(|e| &e.name.location == at);
    let place = locator.at.clone().or(match &locator.element {
        Some(LocatorElement::Place(at)) => Some(at.clone()),
        _ => None,
    });
    let by_element = match &locator.element {
        Some(LocatorElement::Key(k)) => one(&|e| e.name.key.as_ref() == Some(k))
            .map(|l| (l, ElementMatch::Key))
            // A key written as a place: an element without a key.
            .or_else(|| places(k).filter(exists).map(|l| (l, ElementMatch::Place))),
        Some(LocatorElement::Shape(id)) => {
            one(&|e| c_nv_pr(e.element).and_then(|nv| nv.id) == Some(i64::from(*id)))
                .map(|l| (l, ElementMatch::Shape))
        }
        _ => None,
    };
    let element = by_element
        .or_else(|| {
            locator
                .name
                .as_ref()
                .and_then(|name| one(&|e| written_name(deck, e.element).as_ref() == Some(name)))
                .map(|l| (l, ElementMatch::Name))
        })
        .or_else(|| place.filter(exists).map(|l| (l, ElementMatch::Place)))
        .ok_or(LocatorError::NoElement { slide })?;
    Ok(Resolved {
        slide,
        slide_by,
        same_content,
        element: Some(element),
    })
}

/// The text of the element at `location` of slide `slide`, as a copy of its text gives it:
/// a shape's paragraphs one a line, a table's rows one a line with their cells separated by
/// tabs (a cell holding a tab, a line feed or a quote quoted as a spreadsheet reads it), a
/// group's members' texts one after another. `None` for an element that holds no text.
#[must_use]
pub fn element_text(deck: &Deck, slide: usize, location: &[usize]) -> Option<String> {
    element_text_in(tree_of(deck, slide)?, location)
}

/// [`element_text`] for the element at `location` of the shape tree `tree`: a slide's, a
/// master's or a slide layout's.
#[must_use]
pub fn element_text_in(tree: &p::GroupShape, location: &[usize]) -> Option<String> {
    text_of(child_at(tree, location)?)
}

/// The default name of the element at `location` of slide `slide`, whose word tells what kind
/// of element it is ([`DefaultName::kind`]).
#[must_use]
pub fn element_default_name(deck: &Deck, slide: usize, location: &[usize]) -> Option<DefaultName> {
    DefaultName::of(child_at(tree_of(deck, slide)?, location)?)
}

/// The shape tree of slide `slide`.
fn tree_of(deck: &Deck, slide: usize) -> Option<&p::GroupShape> {
    let slide = &deck.slides.get(slide)?.slide;
    slide.c_sld.as_deref()?.sp_tree.as_deref()
}

/// The element at `location` of the shape tree `tree`.
fn child_at<'t>(
    tree: &'t p::GroupShape,
    location: &[usize],
) -> Option<&'t p::GroupShapeChoiceChoice> {
    let (last, groups) = location.split_last()?;
    let mut group = tree;
    for i in groups {
        match group.choice.get(*i)? {
            p::GroupShapeChoiceChoice::GrpSp(g) => group = g,
            _ => return None,
        }
    }
    group.choice.get(*last)
}

fn text_of(child: &p::GroupShapeChoiceChoice) -> Option<String> {
    match child {
        p::GroupShapeChoiceChoice::Sp(s) => s.tx_body.as_deref().map(body_text),
        p::GroupShapeChoiceChoice::GraphicFrame(f) => table_of(f).map(table_text),
        p::GroupShapeChoiceChoice::GrpSp(g) => {
            let texts: Vec<String> = g
                .choice
                .iter()
                .filter_map(text_of)
                .filter(|t| !t.is_empty())
                .collect();
            (!texts.is_empty()).then(|| texts.join("\n"))
        }
        _ => None,
    }
}

/// A table's text as tab-separated rows.
fn table_text(table: &a::Table) -> String {
    table
        .tr
        .iter()
        .map(|row| {
            row.tc
                .iter()
                .map(|cell| {
                    let covered = cell.h_merge == Some(true) || cell.v_merge == Some(true);
                    let text = match (&cell.tx_body, covered) {
                        (Some(body), false) => body_text(body),
                        _ => String::new(),
                    };
                    tsv_cell(&text)
                })
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A cell's text in a tab-separated row: quoted, with its quotes doubled, when it holds a tab,
/// a line feed or a quote.
fn tsv_cell(text: &str) -> String {
    if text.contains(['\t', '\n', '"']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// A place as written, from 1 and joined by dots, as indices from 0.
fn places(text: &str) -> Option<Vec<usize>> {
    text.split('.')
        .map(|i| i.parse::<usize>().ok()?.checked_sub(1))
        .collect()
}

/// A place as indices from 0, written from 1 and joined by dots.
fn place_text(at: &[usize]) -> String {
    at.iter()
        .map(|i| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join(".")
}

impl fmt::Display for Locator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.file.as_deref().unwrap_or(""))?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        f.write_str("#")?;
        match (self.slide_id, &self.key) {
            (Some(id), _) => write!(f, "sld{id}")?,
            (None, Some(key)) => f.write_str(key)?,
            (None, None) => write!(f, "{}", self.slide.unwrap_or_default())?,
        }
        match &self.element {
            Some(LocatorElement::Key(key)) => write!(f, "/{key}")?,
            Some(LocatorElement::Shape(id)) => write!(f, "/sp{id}")?,
            Some(LocatorElement::Place(at)) => write!(f, "/{}", place_text(at))?,
            None => {}
        }
        if let Some(name) = &self.name {
            write!(f, " {}", serde_json::to_string(name).unwrap_or_default())?;
        }
        let mut notes = Vec::new();
        if let Some(n) = self.slide {
            notes.push(format!("slide {n}"));
        }
        if let (Some(at), Some(LocatorElement::Key(_) | LocatorElement::Place(_))) =
            (&self.at, &self.element)
        {
            notes.push(format!("element {}", place_text(at)));
        }
        if let Some(h) = &self.hash {
            notes.push(format!("@{h}"));
        }
        if !notes.is_empty() {
            write!(f, "  ({})", notes.join(", "))?;
        }
        Ok(())
    }
}

impl FromStr for Locator {
    type Err = LocatorError;

    /// Reads a locator from the first word of `text` holding a `#`, with the name and the
    /// parenthesis that follow it, so a locator pasted inside a sentence is found.
    fn from_str(text: &str) -> Result<Self, LocatorError> {
        count(|work| work.reads += 1);
        let syntax = |why: &str| LocatorError::Syntax(why.to_string());
        if let Some(start) = text.find("sg:") {
            return earlier_form(&text[start + 3..]);
        }
        let start = text
            .split_whitespace()
            .find(|w| w.contains('#'))
            .and_then(|w| text.find(w))
            .ok_or_else(|| syntax("it names no slide after a `#`"))?;
        let mut rest = &text[start..];
        if let Some(end) = rest.find('\n') {
            rest = &rest[..end];
        }
        let word_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (head, mut tail) = rest.split_at(word_end);
        let (file, refs) = head.split_once('#').ok_or_else(|| syntax("no `#`"))?;
        let mut out = Locator::default();
        let (file, line) = match file.rsplit_once(':') {
            Some((f, l)) if l.chars().all(|c| c.is_ascii_digit()) && !l.is_empty() => {
                (f, l.parse().ok())
            }
            _ => (file, None),
        };
        out.file = (!file.is_empty()).then(|| file.to_string());
        out.line = line;
        let (slide, element) = match refs.split_once('/') {
            Some((s, e)) => (s, Some(e)),
            None => (refs, None),
        };
        if slide.is_empty() {
            return Err(syntax("the slide after `#` is empty"));
        }
        let is_package = out
            .file
            .as_deref()
            .is_some_and(|f| f.to_ascii_lowercase().ends_with(".pptx"));
        match slide.strip_prefix("sld").and_then(|id| id.parse().ok()) {
            Some(id) if is_package => out.slide_id = Some(id),
            _ => out.key = Some(slide.to_string()),
        }
        out.element = match element {
            None | Some("") => None,
            Some(e) => Some(match e.strip_prefix("sp").and_then(|id| id.parse().ok()) {
                Some(id) if is_package => LocatorElement::Shape(id),
                _ if is_package => LocatorElement::Place(
                    places(e).ok_or_else(|| syntax("the element is no place"))?,
                ),
                _ => LocatorElement::Key(e.to_string()),
            }),
        };
        tail = tail.trim_start();
        if tail.starts_with('"') {
            let end = json_string_end(tail).ok_or_else(|| syntax("the name is not closed"))?;
            out.name = Some(
                serde_json::from_str(&tail[..end])
                    .map_err(|e| syntax(&format!("the name: {e}")))?,
            );
            tail = tail[end..].trim_start();
        }
        if let Some(notes) = tail.strip_prefix('(').and_then(|t| t.split_once(')')) {
            for note in notes.0.split(',').map(str::trim) {
                if let Some(h) = note.strip_prefix('@') {
                    out.hash = Some(h.to_ascii_lowercase());
                } else if let Some(n) = note.strip_prefix("slide ") {
                    out.slide = n.trim().parse().ok();
                } else if let Some(at) = note.strip_prefix("element ") {
                    out.at = places(at.trim());
                }
            }
        }
        Ok(out)
    }
}

/// Reads the `field=value` form that preceded this one, so a string pasted from it still
/// finds its element: `slide`, `key`, `hash`, `element`, `shape`, `name` and `at` (indices from
/// 0 joined by dots); other fields are passed over.
fn earlier_form(text: &str) -> Result<Locator, LocatorError> {
    let syntax = |why: &str| LocatorError::Syntax(why.to_string());
    let mut rest = text.lines().next().unwrap_or("");
    let mut fields = BTreeMap::new();
    loop {
        rest = rest.trim_start();
        let word = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let Some(eq) = rest[..word].find('=') else {
            break;
        };
        let name = rest[..eq].to_string();
        rest = &rest[eq + 1..];
        let value = if rest.starts_with('"') {
            let end =
                json_string_end(rest).ok_or_else(|| syntax("a quoted value is not closed"))?;
            let v: String =
                serde_json::from_str(&rest[..end]).map_err(|e| syntax(&e.to_string()))?;
            rest = &rest[end..];
            v
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let v = rest[..end].to_string();
            rest = &rest[end..];
            v
        };
        fields.insert(name, value);
    }
    let at = fields.get("at").and_then(|a| {
        a.split('.')
            .map(|i| i.parse().ok())
            .collect::<Option<Vec<usize>>>()
    });
    let element = match (fields.get("element"), fields.get("shape")) {
        (Some(k), _) => Some(LocatorElement::Key(k.clone())),
        (None, Some(id)) => id.parse().ok().map(LocatorElement::Shape),
        (None, None) => None,
    };
    let out = Locator {
        key: fields.get("key").cloned(),
        slide: fields.get("slide").and_then(|n| n.parse().ok()),
        hash: fields.get("hash").cloned(),
        name: fields.get("name").cloned(),
        element,
        at,
        ..Locator::default()
    };
    if out.slide.is_none() && out.key.is_none() && out.hash.is_none() {
        return Err(syntax("it names no slide"));
    }
    Ok(out)
}

/// The end (one past the closing quote) of the JSON string `text` starts with.
fn json_string_end(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in text.char_indices().skip(1) {
        match (escaped, c) {
            (true, _) => escaped = false,
            (false, '\\') => escaped = true,
            (false, '"') => return Some(i + 1),
            _ => {}
        }
    }
    None
}
