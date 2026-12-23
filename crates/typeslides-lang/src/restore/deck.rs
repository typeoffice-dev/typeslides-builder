//! A slide the deck no longer has, back where it stood.

use std::iter::once;

use typecore_author::edit::insert_child;
use typecore_doc::Built;
use typecore_lang::QueryError;
use typecore_registry::Node;
use typeslides_doc::DeckModel;

use super::PutBack;
use super::jsx::Jsx;
use super::patches::together;
use super::place::{Coming, Drawn, Written};
use super::slides::{index, nodes, parent_of};
use crate::build_diff::{BuildSources, slide_node};

/// The component a section of the slide list is written as, and its prop that names it.
const SECTION: &str = "Section";
const NAME: &str = "name";

/// What puts the slide keyed `slide` of `then` back in the deck `now`, which no longer has it: what
/// the slide list of `then` draws it by, beside the nearest slide of its section that the deck
/// still has; where it has none, in the section of that name, and else beside the nearest slide
/// of the deck.
///
/// # Errors
///
/// A slide `then` does not have or `now` has, and a slide list no source of the deck writes.
pub fn slide_revival(
    now: &BuildSources<'_>,
    then: &BuildSources<'_>,
    slide: &str,
) -> Result<PutBack, QueryError> {
    let missing = || QueryError::edit(format!("the other build has no slide {slide}"));
    let unwritten = || QueryError::edit(format!("no source writes the place of the slide {slide}"));
    let at = index(then.built, slide).ok_or_else(missing)?;
    if index(now.built, slide).is_some() {
        return Err(QueryError::edit(format!("the deck has the slide {slide}")));
    }
    let there = slide_node(then, at).ok_or_else(missing)?;
    let home = parent_of(then.tree, there).ok_or_else(missing)?;
    let (parent, sibling) = place(now, then, home, at).ok_or_else(unwritten)?;
    let to = Written::of(now.files, parent).ok_or_else(unwritten)?;
    // The child the slide goes beside may draw more slides, which stay together.
    let index_there = sibling.and_then(|Beside { slide, after }| {
        let own = to.drawing(slide)?;
        Some(own + usize::from(after))
    });
    let start = to.jsx.ranges.range.start;
    let inside = to.children.first().map_or(start, |child| child.start);
    let into = (to.jsx.file, inside);
    let gone = |node: &Node| slide_at(then, node).is_none_or(|at| held(now, then, at).is_none());
    let Coming {
        text,
        imports,
        files,
        ..
    } = Drawn::of(then.files, home, there, &gone)
        .and_then(|drawn| drawn.carried(now.files, then.files, into))
        .or_else(|| {
            let jsx = Jsx::at(then.files, there.source.as_ref()?)?;
            Drawn::alone(&jsx, there).carried(now.files, then.files, into)
        })
        .unwrap_or_else(|| Coming::printed(now.files, then.files, there));
    let patch = insert_child(to.jsx.file, to.jsx.source, start, index_there, &text)
        .map_err(|e| QueryError::edit(e.to_string()))?;
    Ok(PutBack {
        edits: together(now.files, once(patch).chain(imports).collect(), None),
        files,
    })
}

/// A slide of the deck another goes beside.
struct Beside<'n> {
    slide: &'n Node,
    /// Whether the other goes after it.
    after: bool,
}

/// What the slide at `at` of `then`, which stood in `home`, goes into in `now`, with the slide it
/// goes beside there; none for the end.
fn place<'n>(
    now: &BuildSources<'n>,
    then: &BuildSources<'_>,
    home: &Node,
    at: usize,
) -> Option<(&'n Node, Option<Beside<'n>>)> {
    let own = |i: &usize| {
        slide_node(then, *i).is_some_and(|node| nodes(home).any(|n| n.path == node.path))
    };
    let earlier = (0..at).rev();
    let later = at + 1..DeckModel::of(then.built).deck.slides.len();
    let beside = |(i, after): (usize, bool)| {
        let slide = slide_node(now, held(now, then, i)?)?;
        Some((parent_of(now.tree, slide)?, Some(Beside { slide, after })))
    };
    let sections = || nodes(now.tree).filter(|node| node.component == SECTION);
    let same = || {
        let mut sections = sections();
        let name = (home.component == SECTION).then(|| home.props.get(NAME))??;
        sections.find(|section| section.props.get(NAME) == Some(name))
    };
    earlier
        .clone()
        .take_while(own)
        .map(|i| (i, true))
        .chain(later.clone().take_while(own).map(|i| (i, false)))
        .find_map(beside)
        .or_else(|| Some((same()?, None)))
        .or_else(|| {
            let mut others = earlier.map(|i| (i, true)).chain(later.map(|i| (i, false)));
            others.find_map(beside)
        })
        .or_else(|| Some((sections().last().unwrap_or(now.tree), None)))
}

/// The index in `now` of the slide at `at` of `then`.
fn held(now: &BuildSources<'_>, then: &BuildSources<'_>, at: usize) -> Option<usize> {
    index(now.built, key(then.built, at))
}

/// The key of the slide at `at`.
fn key(built: &Built, at: usize) -> &str {
    &DeckModel::of(built).deck.slides[at].key
}

/// The index of the slide `node` is.
fn slide_at(src: &BuildSources<'_>, node: &Node) -> Option<usize> {
    (0..DeckModel::of(src.built).deck.slides.len())
        .find(|&at| slide_node(src, at).is_some_and(|slide| slide.path == node.path))
}
