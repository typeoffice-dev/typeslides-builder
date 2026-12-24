//! The review diagnostics as the passes make them: each with the elements it was found at,
//! placed where they were written once every pass has run.
//!
//! A diagnostic names its element by the JSX element path of the node it was written at,
//! and that path is not an identity: the elements a library call expands to all stand at
//! the call, and an element the build recorded no site for takes its slide's. What a finding
//! concerns is therefore carried from the place a pass found it, and never read back from
//! the diagnostic. A finding is placed at the end ([`place`]), from the sites of the build
//! being reviewed: a slide's findings kept from an earlier review are placed where its
//! elements stand now, which the lines an edit added above them move.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_registry::layout::PartPlan;
use typecore_registry::sites::ShapeSite;
use typecore_registry::{Diagnostic, Site};

use super::inventory::{Item, Slide};
use crate::slide_plan;

/// An element of the deck: its slide's index in the deck and its location in the slide's
/// shape tree.
pub(super) type Spot = (usize, Vec<usize>);

/// Where a finding is placed.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Place {
    /// Where the element at its first spot was written, else where its slide was.
    Element,
    /// Where its slide was written.
    Slide(usize),
    /// Where the `Box` at a path in its slide's layout tree was written, or its slide for the
    /// layout of the slide itself (an empty path).
    Layout(usize, Vec<usize>),
    /// Where it was placed when it was made, or nowhere: a deck's finding.
    Made,
}

/// A review diagnostic and the elements it was found at.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Finding {
    pub diagnostic: Diagnostic,
    /// One element for most codes, both elements of the pair for `layout-overlap`, the
    /// elements a layout has no room for, none for a finding that concerns the deck or a slide
    /// as a whole.
    pub at: Vec<Spot>,
    pub place: Place,
}

impl Finding {
    /// The finding as made for the slide now at `index`, found when it stood at another.
    pub fn moved_to(mut self, index: usize) -> Self {
        for (slide, _) in &mut self.at {
            *slide = index;
        }
        if let Place::Slide(slide) | Place::Layout(slide, _) = &mut self.place {
            *slide = index;
        }
        self
    }
}

/// The findings of the review passes, in the order they were made.
#[derive(Debug, Default)]
pub(super) struct Found(Vec<Finding>);

impl Found {
    /// A finding that concerns no element of a shape tree, placed as it was made.
    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.0.push(Finding {
            diagnostic,
            at: Vec::new(),
            place: Place::Made,
        });
    }

    /// A finding about the slide at `index` as a whole, placed where the slide was written.
    pub fn slide(&mut self, index: usize, diagnostic: Diagnostic) {
        self.0.push(Finding {
            diagnostic,
            at: Vec::new(),
            place: Place::Slide(index),
        });
    }

    /// A finding at `item` of `slide`, placed where the element was written.
    pub fn at(&mut self, slide: &Slide<'_>, item: &Item<'_>, diagnostic: Diagnostic) {
        self.element((slide.index, item.location.clone()), diagnostic);
    }

    /// A finding at the element at `spot`, placed where the element was written.
    pub fn element(&mut self, spot: Spot, diagnostic: Diagnostic) {
        self.0.push(Finding {
            diagnostic,
            at: vec![spot],
            place: Place::Element,
        });
    }

    /// A finding about the layout at `path` in the layout tree of `slide`, found at the elements
    /// at `elements` and placed where the layout was written.
    pub fn layout(
        &mut self,
        slide: &Slide<'_>,
        path: &[usize],
        elements: impl IntoIterator<Item = Vec<usize>>,
        diagnostic: Diagnostic,
    ) {
        self.0.push(Finding {
            diagnostic,
            at: elements.into_iter().map(|at| (slide.index, at)).collect(),
            place: Place::Layout(slide.index, path.to_vec()),
        });
    }

    /// A finding about two elements of `slide`, placed where the first was written.
    pub fn between(
        &mut self,
        slide: &Slide<'_>,
        first: &Item<'_>,
        second: &Item<'_>,
        diagnostic: Diagnostic,
    ) {
        self.0.push(Finding {
            diagnostic,
            at: vec![
                (slide.index, first.location.clone()),
                (slide.index, second.location.clone()),
            ],
            place: Place::Element,
        });
    }

    pub fn into_findings(self) -> Vec<Finding> {
        self.0
    }
}

/// Every finding placed where `built` wrote what it concerns: an element's finding at the
/// element's site, or its slide's where the build recorded none; a layout's at its `Box`; a
/// slide's at the slide's.
/// An element's site is looked up among its own slide's sites only
/// ([`Sites::unit_run`](typecore_registry::sites::Sites::unit_run)), so placing reads the
/// slides the findings are on and no other.
pub(super) fn place(findings: Vec<Finding>, built: &Built) -> Vec<Finding> {
    findings
        .into_iter()
        .map(|mut f| {
            let site = match &f.place {
                Place::Made => None,
                Place::Slide(s) => Some(slide_site(built, *s)),
                Place::Layout(s, path) => Some(layout_site(built, *s, path)),
                Place::Element => {
                    f.at.first()
                        .map(|(s, location)| element_site(built, *s, location))
                }
            };
            if let Some(site) = site {
                f.diagnostic = f.diagnostic.at(site);
            }
            f
        })
        .collect()
}

/// The site of the slide at `index` of `built`, empty where the build recorded none.
pub(crate) fn slide_site(built: &Built, index: usize) -> Site {
    built
        .sites
        .units
        .get(index)
        .map(|site| Site::clone(site))
        .unwrap_or_default()
}

/// The site of the `Box` at `path` in the layout tree of the slide at `index` of `built`, or the
/// slide's for the layout of the slide itself.
fn layout_site(built: &Built, index: usize, path: &[usize]) -> Site {
    slide_plan(built, index)
        .and_then(|plan| plan.boxes.get(&plan.container_at(path)?.key))
        .map_or_else(|| slide_site(built, index), Site::clone)
}

/// The site of the element at `location` of the slide at `index` of `built`, the last one
/// recorded there, or the slide's where the build recorded none.
pub(crate) fn element_site(built: &Built, index: usize, location: &[usize]) -> Site {
    built
        .sites
        .unit_run(index)
        .iter()
        .rev()
        .find(|s| s.location == location)
        .map_or_else(|| slide_site(built, index), |s| s.site.clone())
}

/// Which of a slide's own passes a run of findings came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Pass {
    Layout,
    Visual,
    Redundant,
    Breathing,
    Access,
}

/// The sites of one slide a placing read: the slide's index, its shape sites, its layout plan
/// with the sites of its `Box`es and its own site, held so a build that kept them is told apart
/// by pointer.
#[derive(Clone)]
pub(crate) struct PlacedBy {
    index: usize,
    shapes: Option<Arc<[ShapeSite]>>,
    layouts: Option<Arc<PartPlan>>,
    slide: Option<Arc<Site>>,
}

impl PlacedBy {
    /// What placing a finding of the slide at `index` of `built` reads.
    pub(crate) fn of(built: &Built, index: usize) -> Self {
        PlacedBy {
            index,
            shapes: built.sites.parts.units.get(index).cloned(),
            layouts: slide_plan(built, index).cloned(),
            slide: built.sites.units.get(index).cloned(),
        }
    }

    /// What placing `finding` reads of `built`: none for a finding placed as it was made.
    pub(super) fn of_finding(built: &Built, finding: &Finding) -> Option<Self> {
        match &finding.place {
            Place::Made => None,
            Place::Slide(s) | Place::Layout(s, _) => Some(PlacedBy::of(built, *s)),
            Place::Element => finding.at.first().map(|(s, _)| PlacedBy::of(built, *s)),
        }
    }

    /// Whether `built` holds the sites this placing read, at the same index.
    pub(crate) fn holds(&self, built: &Built) -> bool {
        self.holds_at(built, self.index)
    }

    /// Whether `built` holds the sites this placing read, now at `index`.
    pub(crate) fn holds_at(&self, built: &Built, index: usize) -> bool {
        if index != self.index {
            return false;
        }
        same(&self.shapes, built.sites.parts.units.get(index))
            && same(&self.layouts, slide_plan(built, index))
            && same(&self.slide, built.sites.units.get(index))
    }
}

/// Whether a build still holds the record a placing read, or still none.
fn same<T: ?Sized>(read: &Option<Arc<T>>, held: Option<&Arc<T>>) -> bool {
    match (read, held) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// One slide's findings of one pass as placed and lowered, with what placing them read.
struct PlacedRun {
    /// The reading of the slide the findings came from.
    reading: u64,
    by: PlacedBy,
    diagnostics: Vec<Arc<Diagnostic>>,
}

/// Each slide's own findings as placed ([`place`]) and lowered by the deck config, by slide
/// key and pass, so a review places again only the slides read again, moved, or whose sites
/// the build wrote again, and hands every other run on as the diagnostics it made before.
///
/// Bound: one run per pass of each slide of the last review that has findings.
#[derive(Default)]
pub(super) struct PlacedRuns {
    runs: HashMap<String, BTreeMap<Pass, PlacedRun>>,
    /// Findings placed so far: those of the runs placed again.
    placed: u64,
}

impl PlacedRuns {
    /// `findings` of pass `pass` of the slide keyed `key` (its reading `reading`, made at
    /// `read_at`), now at `index` of `built`, placed and lowered by `lower`: the last
    /// placing's where the reading, the index and the slide's sites are the ones it placed by.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn placed(
        &mut self,
        key: &str,
        pass: Pass,
        reading: u64,
        read_at: usize,
        index: usize,
        built: &Built,
        findings: &[Finding],
        lower: &dyn Fn(Finding) -> Diagnostic,
    ) -> &[Arc<Diagnostic>] {
        let held = self
            .runs
            .get(key)
            .and_then(|runs| runs.get(&pass))
            .is_some_and(|run| run.reading == reading && run.by.holds_at(built, index));
        if !held {
            self.placed += findings.len() as u64;
            let moved: Vec<Finding> = findings
                .iter()
                .map(|f| {
                    if read_at == index {
                        f.clone()
                    } else {
                        f.clone().moved_to(index)
                    }
                })
                .collect();
            let diagnostics = place(moved, built)
                .into_iter()
                .map(|f| Arc::new(lower(f)))
                .collect();
            let run = PlacedRun {
                reading,
                by: PlacedBy::of(built, index),
                diagnostics,
            };
            match self.runs.get_mut(key) {
                Some(runs) => {
                    runs.insert(pass, run);
                }
                None => {
                    self.runs
                        .insert(key.to_string(), BTreeMap::from([(pass, run)]));
                }
            }
        }
        self.runs
            .get(key)
            .and_then(|runs| runs.get(&pass))
            .map_or(&[], |run| run.diagnostics.as_slice())
    }

    /// Forgets the runs of the slides not keyed in `keys`.
    pub(super) fn retain(&mut self, keys: &BTreeSet<&str>) {
        self.runs.retain(|key, _| keys.contains(key.as_str()));
    }

    /// Forgets every run.
    pub(super) fn clear(&mut self) {
        self.runs.clear();
    }

    /// Counts `findings` placed outside a slide's own runs.
    pub(super) fn count(&mut self, findings: u64) {
        self.placed += findings;
    }

    /// How many findings were placed rather than handed on from the last placing.
    pub(super) fn findings_placed(&self) -> u64 {
        self.placed
    }
}
