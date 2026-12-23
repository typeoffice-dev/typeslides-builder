//! What stands somewhere else, or nowhere any more: an element out of the order it had, one the
//! deck no longer has, a whole slide.

use std::collections::BTreeSet;
use std::iter::once;
use std::ops::Range;

use typecore_author::edit::{Patch, insert_child, whole_lines, written_children};
use typecore_author::{ChildPart, offset};
use typecore_doc::Files;
use typecore_lang::QueryError;
use typecore_registry::{Node, Prop};
use typeslides_author::print_element;

use super::PutBack;
use super::jsx::{Carried, Jsx, carried, copies, imported};
use super::patches::{Move, changed, together};
use super::slides::{Slides, nodes, parent_of};
use crate::build_diff::BuildSources;

/// The component a slide is written as.
const SLIDE: &str = "Slide";

/// The move that puts `here` back after the elements it followed in the other build, where it is
/// `there`; none where its JSX is no child of its own: one that draws others moves them too.
pub(super) fn moved_back(slides: &Slides<'_>, here: &Node, there: &Node) -> Option<Move> {
    let around = parent_of(slides.here, here)?;
    let home = parent_of(slides.there, there)?;
    let from = Written::of(slides.now.files, around)?;
    let to = Written::of(slides.now.files, slides.held(home)?)?;
    let start = from.own(around, here)?.start;
    let after = before(home, there).find_map(|sibling| to.drawing(slides.held(sibling)?));
    let mut index = after.map_or(0, |after| after + 1);
    // The place is counted once the element is taken out.
    if from.jsx.file == to.jsx.file && to.children[..index].iter().any(|c| c.start == start) {
        index -= 1;
    }
    Some(Move {
        from: (from.jsx.file.to_string(), start),
        to: (to.jsx.file.to_string(), to.jsx.ranges.range.start),
        index,
    })
}

/// The patch that takes `node`, which stands in `around`, out of the deck now with the lines it
/// alone stands on; none where its JSX is no child of its own.
pub(super) fn taken_out(slides: &Slides<'_>, around: &Node, node: &Node) -> Option<Patch> {
    let from = Written::of(slides.now.files, around)?;
    let own = from.own(around, node)?;
    let lines = whole_lines(from.jsx.source, own);
    Some(Patch::new(from.jsx.file, lines, ""))
}

/// A node's JSX with the children the JSX runtime receives, by their ranges.
pub(super) struct Written<'f> {
    pub(super) jsx: Jsx<'f>,
    pub(super) children: Vec<Range<usize>>,
}

impl<'f> Written<'f> {
    pub(super) fn of(files: &'f Files, node: &Node) -> Option<Written<'f>> {
        let jsx = Jsx::at(files, node.source.as_ref()?)?;
        let children = written_children(jsx.file, jsx.source, jsx.ranges.range.start).ok()?;
        Some(Written { jsx, children })
    }

    /// Which of the children draws `node`: the one its JSX, or the call it was built in, is
    /// written in.
    pub(super) fn drawing(&self, node: &Node) -> Option<usize> {
        node.source
            .iter()
            .chain(&node.call_stack)
            .filter(|at| at.file == self.jsx.file)
            .filter_map(|at| offset(self.jsx.source, at.line, at.column))
            .find_map(|start| self.children.iter().position(|c| c.contains(&start)))
    }

    /// The JSX of `node`, one of `around`'s children, where it is a child of its own: an element
    /// that draws no other child, not an expression that gives some.
    fn own(&self, around: &Node, node: &Node) -> Option<&Range<usize>> {
        let own = self.drawing(node)?;
        let drawn = nodes(around).filter(|child| self.drawing(child) == Some(own));
        let own = &self.children[own];
        let mut parts = self.jsx.ranges.parts.iter();
        let element = parts.any(|part| matches!(part, ChildPart::Element(range) if range == own));
        (drawn.count() == 1 && element).then_some(own)
    }
}

/// The element children of `parent` that stand before `node`, the nearest first.
fn before<'n>(parent: &'n Node, node: &Node) -> impl Iterator<Item = &'n Node> {
    let ahead: Vec<&Node> = nodes(parent)
        .take_while(|sibling| sibling.path != node.path)
        .collect();
    ahead.into_iter().rev()
}

/// The files of `then` that `node` and the nodes inside it name and `now` no longer has.
fn lost_by(now: &Files, then: &Files, node: &Node) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = node
        .props
        .values()
        .flat_map(|value| lost(now, then, value))
        .collect();
    out.extend(nodes(node).flat_map(|node| lost_by(now, then, node)));
    out
}

/// The files of `then` that `value` names and `now` no longer has.
pub(super) fn lost(now: &Files, then: &Files, value: &Prop) -> BTreeSet<String> {
    match value {
        Prop::String(name) => (then.contains_key(name) && !now.contains_key(name))
            .then(|| name.clone())
            .into_iter()
            .collect(),
        Prop::List(items) => items.iter().flat_map(|v| lost(now, then, v)).collect(),
        Prop::Object(entries) => entries.values().flat_map(|v| lost(now, then, v)).collect(),
        _ => BTreeSet::new(),
    }
}

/// An element the deck no longer has, as it comes back.
#[derive(Debug, Clone, PartialEq)]
pub struct Revival {
    pub back: PutBack,
    /// What comes back, by its element path in the other build: the element asked for, or the
    /// group or box that held it where that is gone with all it held.
    pub element: String,
    /// What it comes back into, by its element path in the deck now: the slide, a group or a
    /// box.
    pub parent: String,
    /// Its index among the elements there; none for the end, where the element it followed is
    /// gone too.
    pub place: Option<usize>,
}

/// What puts the element at the path `element` of the slide keyed `slide` of `then` back in the
/// deck `now`, which no longer has it: its JSX as `then` wrote it, after the element it followed
/// there.
///
/// # Errors
///
/// A slide one of the builds does not have, an element `then` does not have or `now` has, and
/// one that stood where no source of the deck writes the children.
pub fn revival(
    now: &BuildSources<'_>,
    then: &BuildSources<'_>,
    slide: &str,
    element: &str,
) -> Result<Revival, QueryError> {
    let slides = Slides::of(now, then, slide)
        .ok_or_else(|| QueryError::edit(format!("one of the builds has no slide {slide}")))?;
    let asked = slides
        .other(element)
        .ok_or_else(|| no_element(element.to_string()))?;
    if slides.held(asked).is_some() {
        return Err(QueryError::edit(format!("{element} is in the deck now")));
    }
    let Returned {
        patches,
        files,
        back,
        parent,
        place,
    } = returned(&slides, asked)?;
    Ok(Revival {
        back: PutBack {
            edits: together(now.files, patches, None),
            files,
        },
        element: back.path.to_string(),
        parent: parent.path.to_string(),
        place,
    })
}

/// What writes `asked`, a node of the other build the deck no longer has and that draws no shape,
/// into what it stood in, with the files that come back with it; none where no source writes it
/// there.
pub(super) fn come_back(
    slides: &Slides<'_>,
    asked: &Node,
) -> Option<(Vec<Patch>, BTreeSet<String>)> {
    let Returned { patches, files, .. } = returned(slides, asked).ok()?;
    Some((patches, files))
}

fn no_element(element: String) -> QueryError {
    QueryError::NoElement { element }
}

/// A node that comes back.
struct Returned<'s> {
    patches: Vec<Patch>,
    /// The files that come back with it.
    files: BTreeSet<String>,
    /// What comes back: the node asked for, or what held it.
    back: &'s Node,
    /// What it comes back into.
    parent: &'s Node,
    /// Its index among the elements there; none for the end.
    place: Option<usize>,
}

/// What puts `asked`, a node of the other build the deck no longer has, back after the one it
/// followed there.
fn returned<'s>(slides: &Slides<'s>, asked: &'s Node) -> Result<Returned<'s>, QueryError> {
    let (now, then) = (slides.now, slides.then);
    let missing = || no_element(asked.path.to_string());
    // What comes back, and what it stood in or was itself where the deck still has the parent.
    let (mut back, mut gone) = (asked, asked);
    let (home, parent) = loop {
        let home = parent_of(slides.there, gone).ok_or_else(missing)?;
        if let Some(parent) = slides.held(home) {
            break (home, parent);
        }
        if back.path == gone.path && !slides.holds_some_of(home) {
            back = home;
        }
        gone = home;
    };
    let unwritten = || QueryError::edit(format!("no source writes the children of {}", home.path));
    let to = Written::of(now.files, parent).ok_or_else(unwritten)?;
    // What drew it: its own JSX, or a call or an expression that drew others with it, which are
    // all gone too or stay as they are.
    let stood = parent_of(slides.there, back).ok_or_else(missing)?;
    let drawn = Drawn::of(then.files, stood, back, &|sibling| {
        slides.held(sibling).is_none()
    });
    let start = to.jsx.ranges.range.start;
    let inside = to.children.first().map_or(start, |child| child.start);
    let Coming {
        text,
        imports,
        files,
        nodes: nodes_back,
    } = drawn
        .and_then(|drawn| drawn.carried(now.files, then.files, (to.jsx.file, inside)))
        .unwrap_or_else(|| Coming::printed(now.files, then.files, back));
    let first = if back.path == gone.path {
        nodes_back.first().copied().unwrap_or(gone)
    } else {
        gone
    };
    let followed = before(home, first).next();
    let (index, place) = match followed.map(|sibling| slides.held(sibling)) {
        // It was the first.
        None => (Some(0), Some(0)),
        Some(Some(sibling)) => (
            to.drawing(sibling).map(|at| at + 1),
            nodes(parent)
                .position(|n| n.path == sibling.path)
                .map(|at| at + 1),
        ),
        Some(None) => (None, None),
    };
    let patch = insert_child(to.jsx.file, to.jsx.source, start, index, &text)
        .map_err(|e| QueryError::edit(e.to_string()))?;
    Ok(Returned {
        patches: once(patch).chain(imports).collect(),
        files,
        back,
        parent,
        place: index.and(place),
    })
}

/// The JSX that drew a node: a child written in what the node stood in.
pub(super) struct Drawn<'f, 'n> {
    file: &'f str,
    range: Range<usize>,
    /// Every node it drew.
    with: Vec<&'n Node>,
}

impl<'f, 'n> Drawn<'f, 'n> {
    /// What drew `node` in `stood`, by the modules `files`; none where it drew one that is not
    /// `gone` too, or no document source writes it.
    pub(super) fn of(
        files: &'f Files,
        stood: &'n Node,
        node: &Node,
        gone: &dyn Fn(&Node) -> bool,
    ) -> Option<Drawn<'f, 'n>> {
        let from = Written::of(files, stood)?;
        let own = from.drawing(node)?;
        let with: Vec<&Node> = nodes(stood)
            .filter(|sibling| from.drawing(sibling) == Some(own))
            .collect();
        with.iter().all(|node| gone(node)).then(|| Drawn {
            file: from.jsx.file,
            range: from.children[own].clone(),
            with,
        })
    }

    /// The JSX `node` itself was written as.
    pub(super) fn alone(jsx: &Jsx<'f>, node: &'n Node) -> Drawn<'f, 'n> {
        Drawn {
            file: jsx.file,
            range: jsx.ranges.range.clone(),
            with: vec![node],
        }
    }

    /// It as it is written at `into`, a place in a module of `now`; none where a name it reads
    /// means something else there.
    pub(super) fn carried(
        self,
        now: &Files,
        then: &Files,
        into: (&str, usize),
    ) -> Option<Coming<'n>> {
        let Carried {
            text,
            imports,
            mut files,
        } = carried(now, then, (self.file, &self.range), into)?;
        files.extend(self.with.iter().flat_map(|node| lost_by(now, then, node)));
        Some(Coming {
            text,
            imports,
            files,
            nodes: self.with,
        })
    }
}

/// JSX that comes back into a module of the deck.
pub(super) struct Coming<'n> {
    pub(super) text: String,
    /// The imports of the names it reads that the module does not bind.
    pub(super) imports: Vec<Patch>,
    /// The files it shows or reads that the deck no longer has.
    pub(super) files: BTreeSet<String>,
    /// The nodes it draws.
    pub(super) nodes: Vec<&'n Node>,
}

impl<'n> Coming<'n> {
    /// `node` written out as it was evaluated.
    pub(super) fn printed(now: &Files, then: &Files, node: &'n Node) -> Coming<'n> {
        Coming {
            text: print_element(node),
            imports: Vec::new(),
            files: lost_by(now, then, node),
            nodes: vec![node],
        }
    }
}

/// What makes the slide keyed `slide` as it was in `then`: its module as `then` wrote it, or the
/// slide's own element where the module writes more than this slide.
///
/// # Errors
///
/// A slide one of the builds does not have, and one whose element draws others with it.
pub fn slide_restore(
    now: &BuildSources<'_>,
    then: &BuildSources<'_>,
    slide: &str,
) -> Result<PutBack, QueryError> {
    let slides = Slides::of(now, then, slide)
        .ok_or_else(|| QueryError::edit(format!("one of the builds has no slide {slide}")))?;
    let unwritten = || QueryError::edit(format!("no source writes the slide {slide}"));
    let at = slides.here.source.as_ref().ok_or_else(unwritten)?;
    let mine = Jsx::at(now.files, at).ok_or_else(unwritten)?;
    let other = slides
        .there
        .source
        .as_ref()
        .and_then(|at| Jsx::at(then.files, at))
        .ok_or_else(unwritten)?;
    let mut files = lost_by(now.files, then.files, slides.there);
    let alone = |tree: &Node, file: &str| written_in(tree, file) == 1;
    if mine.file == other.file && alone(now.tree, mine.file) && alone(then.tree, other.file) {
        files.extend(
            imported(then.files, other.file)
                .into_iter()
                .filter(|path| !now.files.contains_key(path)),
        );
        return Ok(PutBack {
            edits: changed(mine.file, mine.source, other.source)
                .into_iter()
                .collect(),
            files,
        });
    }
    if copies(now.tree, at) != 1 {
        return Err(QueryError::edit(format!(
            "the JSX that writes the slide {slide} writes others with it"
        )));
    }
    let range = mine.ranges.range.clone();
    let piece = carried(
        now.files,
        then.files,
        (other.file, &other.ranges.range),
        (mine.file, range.start),
    );
    let (tsx, mut patches) = match piece {
        Some(piece) => {
            files.extend(piece.files);
            (piece.text, piece.imports)
        }
        None => (print_element(slides.there), Vec::new()),
    };
    patches.push(Patch::new(mine.file, range, tsx));
    Ok(PutBack {
        edits: together(now.files, patches, None),
        files,
    })
}

/// How many slides, and the deck around them, `file` writes.
fn written_in(tree: &Node, file: &str) -> usize {
    let own = tree.source.as_ref().is_some_and(|at| at.file == file);
    if tree.component == SLIDE {
        return usize::from(own);
    }
    usize::from(own)
        + nodes(tree)
            .map(|node| written_in(node, file))
            .sum::<usize>()
}
