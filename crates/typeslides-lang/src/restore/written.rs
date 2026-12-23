//! The elements of a slide two builds have otherwise, as the JSX writes them
//! ([`written_changes`]).
//!
//! A difference tells shapes; what a person points at, reads about and puts back is an element.
//! The shapes one library call drew are one element, what a new or a gone element holds comes and
//! goes with it, and a group whose frame follows what changed in it is no change of its own.

use std::collections::{BTreeMap, BTreeSet};
use std::slice;

use typecore_doc::Built;
use typeslides_doc::{ElementDiff, ElementName, SlideChange, SlideDiff};

use super::slides::{Slides, index};
use crate::build_diff::BuildSources;

/// An element of a slide that two builds have otherwise, or one of them has alone.
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenChange {
    /// Whether the deck now, the other build or both have it.
    pub change: SlideChange,
    /// It in the other build; none for one only the deck now has.
    pub then: Option<WrittenElement>,
    /// It in the deck now; none for one only the other build has.
    pub now: Option<WrittenElement>,
}

/// An element of a slide in one build.
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenElement {
    /// Its element path; none for a shape no element path is known of, which is told alone.
    pub element: Option<String>,
    /// The component it is written as.
    pub component: String,
    /// The places in the shape tree of the shapes it is drawn as: those that stand in no other
    /// of its own.
    pub places: Vec<Vec<usize>>,
}

/// The elements of the slide `slide` tells of, as they are written, that differ from `then` to
/// `now`: those the deck has now in the order drawn, then those it no longer has. Empty for a
/// slide only one of the builds has, which differs as a whole.
pub fn written_changes(
    now: &BuildSources<'_>,
    then: &BuildSources<'_>,
    slide: &SlideDiff,
) -> Vec<WrittenChange> {
    let Some(slides) = Slides::of(now, then, &slide.slide) else {
        return Vec::new();
    };
    let mut told = Told::default();
    for changed in &slide.changed {
        match (&changed.before.element, &changed.after.element) {
            (Some(was), Some(is)) => told.changed(is, was),
            _ => told.alone.push(WrittenChange {
                change: SlideChange::Changed,
                then: Some(alone(&changed.before)),
                now: Some(alone(&changed.after)),
            }),
        }
    }
    // A shape more, or one less, of an element both builds have is a change of that element.
    for shape in &slide.added {
        match &shape.element {
            Some(is) => match slides.was(is) {
                Some(was) => told.changed(is, was),
                None => {
                    told.added.insert(is.clone());
                }
            },
            None => told.alone.push(WrittenChange {
                change: SlideChange::Added,
                then: None,
                now: Some(alone(shape)),
            }),
        }
    }
    for shape in &slide.removed {
        match &shape.element {
            Some(was) => match slides.is(was) {
                Some(is) => told.changed(is, was),
                None => {
                    told.removed.insert(was.clone());
                }
            },
            None => told.alone.push(WrittenChange {
                change: SlideChange::Removed,
                then: Some(alone(shape)),
                now: None,
            }),
        }
    }
    told.leave_what_follows(&slides, &slide.changed);
    told.elements(
        &Drawn::of(then.built, &slide.slide),
        &Drawn::of(now.built, &slide.slide),
    )
}

/// The elements that differ, by their paths.
#[derive(Default)]
struct Told {
    /// Those both builds have: the path in the other build by the one now.
    changed: BTreeMap<String, String>,
    added: BTreeSet<String>,
    removed: BTreeSet<String>,
    /// The shapes no element path is known of.
    alone: Vec<WrittenChange>,
}

impl Told {
    fn changed(&mut self, is: &str, was: &str) {
        let was = || was.to_string();
        self.changed.entry(is.to_string()).or_insert_with(was);
    }

    /// Leaves out what a new or a gone element holds, and a group written the same whose frame
    /// alone differs with what it holds.
    fn leave_what_follows(&mut self, slides: &Slides<'_>, shapes: &[ElementDiff]) {
        for held in [&mut self.added, &mut self.removed] {
            let all = held.clone();
            held.retain(|path| !all.iter().any(|around| holds(around, path)));
        }
        let follows = |is: &String, was: &String| {
            let drawn: Vec<&ElementDiff> = shapes
                .iter()
                .filter(|shape| shape.after.element.as_ref() == Some(is))
                .collect();
            let framed = |shape: &ElementDiff| {
                let mut paths = shape.fields.iter().map(|field| &field.difference.path.0);
                shape.moved.is_none() && paths.all(|path| path.starts_with("grpSpPr/xfrm"))
            };
            let framed = !drawn.is_empty() && drawn.into_iter().all(framed);
            let written_alike = || {
                let (here, there) = (slides.element(is), slides.other(was));
                here.zip(there)
                    .is_some_and(|(here, there)| here.props == there.props)
            };
            let holds_one = self.changed.keys().chain(&self.added).any(|e| holds(is, e))
                || self.removed.iter().any(|e| holds(was, e));
            framed && holds_one && written_alike()
        };
        let left: Vec<String> = self
            .changed
            .iter()
            .filter(|(is, was)| follows(is, was))
            .map(|(is, _)| is.clone())
            .collect();
        self.changed.retain(|is, _| !left.contains(is));
    }

    fn elements(self, there: &Drawn, here: &Drawn) -> Vec<WrittenChange> {
        let changed = self.changed.iter().map(|(is, was)| WrittenChange {
            change: SlideChange::Changed,
            then: there.element(was),
            now: here.element(is),
        });
        let added = self.added.iter().map(|is| WrittenChange {
            change: SlideChange::Added,
            then: None,
            now: here.element(is),
        });
        let removed = self.removed.iter().map(|was| WrittenChange {
            change: SlideChange::Removed,
            then: there.element(was),
            now: None,
        });
        let mut out: Vec<WrittenChange> = changed
            .chain(added)
            .chain(removed)
            .chain(self.alone)
            .collect();
        out.sort_by_key(|change| {
            let first = |side: &Option<WrittenElement>| side.as_ref()?.places.first().cloned();
            (
                change.now.is_none(),
                first(&change.now).or_else(|| first(&change.then)),
            )
        });
        out
    }
}

/// Whether the element at the path `around` holds the one at `path`.
fn holds(around: &str, path: &str) -> bool {
    path.strip_prefix(around)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// A shape no element path is known of.
fn alone(shape: &ElementName) -> WrittenElement {
    WrittenElement {
        element: None,
        component: shape.component.clone(),
        places: slice::from_ref(&shape.location).to_vec(),
    }
}

/// What the elements of a slide are drawn as in one build, by their paths: the component each is
/// written as and the places of its shapes.
struct Drawn(BTreeMap<String, (String, Vec<Vec<usize>>)>);

impl Drawn {
    fn of(built: &Built, slide: &str) -> Drawn {
        let mut out: BTreeMap<String, (String, Vec<Vec<usize>>)> = BTreeMap::new();
        let run = index(built, slide).map_or(&[][..], |at| built.sites.unit_run(at));
        for shape in run {
            if let Some(element) = &shape.site.element {
                // The shapes a library component draws are components of their own; what is
                // written is the call they stand in.
                let written = || {
                    let step = element.path.0.last();
                    let component = step.map_or(&element.component, |step| &step.component);
                    (component.clone(), Vec::new())
                };
                let (_, places) = out.entry(element.path.to_string()).or_insert_with(written);
                places.push(shape.location.clone());
            }
        }
        // A group comes before what it holds.
        for (_, places) in out.values_mut() {
            places.sort();
            places.dedup_by(|inside, around| inside.starts_with(around));
        }
        Drawn(out)
    }

    fn element(&self, path: &str) -> Option<WrittenElement> {
        let (component, places) = self.0.get(path)?;
        Some(WrittenElement {
            element: Some(path.to_string()),
            component: component.clone(),
            places: places.clone(),
        })
    }
}
