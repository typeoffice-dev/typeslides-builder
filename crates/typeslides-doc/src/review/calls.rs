//! The components a deck's library calls name, by where each call was written
//! ([`Sites::library_calls`](typecore_registry::Sites)): kept between readings of one deck as
//! an index taken forward run by run, and read per slide for the sources its elements stand
//! at ([`SlideCalls`]).
//!
//! The build holds the calls as runs shared with the builds that kept their slides, so an
//! index taken forward drops the runs the build no longer holds and adds the ones it made,
//! and an edit of one slide indexes that slide's calls alone. A source the calls of several
//! slides stand at (a document component's call of a library component) names one
//! component wherever it stands unless its tag is computed; only then is the last call
//! looked for along the runs in order.
//!
//! Bound: the runs of the last build and one entry per source with the names called there and
//! how often each.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use typecore_doc::Built;
use typecore_registry::node::Source;

/// A run of library calls as the build holds it.
type Run = Arc<[(Source, String)]>;

/// The library calls of a deck by the source each stands at.
#[derive(Default)]
pub struct CallIndex {
    /// The runs indexed, in the build's order.
    runs: Vec<Run>,
    /// The calls added after the last run, indexed with the runs.
    open: Vec<(Source, String)>,
    /// Each source with the components called there and how many calls name each.
    by_source: HashMap<Source, BTreeMap<String, usize>>,
    /// Calls indexed or let go so far.
    indexed: u64,
}

impl CallIndex {
    /// The index of every library call of `built`.
    pub(super) fn of(built: &Built) -> Self {
        let mut index = CallIndex::default();
        index.take(built);
        index
    }

    /// Takes the index to the library calls of `built`: the runs it no longer holds are let
    /// go and the ones it made are added; a run it shares with the last build is read by
    /// pointer alone.
    pub(super) fn take(&mut self, built: &Built) {
        let calls = &built.sites.library_calls;
        // How often each run stands in the build less how often it stood in the last.
        let mut moved: HashMap<*const (Source, String), (isize, &Run)> = HashMap::new();
        for run in calls.shared() {
            moved.entry(run.as_ptr()).or_insert((0, run)).0 += 1;
        }
        let before = std::mem::take(&mut self.runs);
        for run in &before {
            moved.entry(run.as_ptr()).or_insert((0, run)).0 -= 1;
        }
        let open = std::mem::take(&mut self.open);
        for (times, run) in moved.values() {
            for _ in 0..times.unsigned_abs() {
                for (source, name) in run.iter() {
                    if *times > 0 {
                        self.add(source, name);
                    } else {
                        self.forget(source, name);
                    }
                }
            }
        }
        for (source, name) in &open {
            self.forget(source, name);
        }
        for (source, name) in calls.open() {
            self.add(source, name);
        }
        self.runs = calls.shared().to_vec();
        self.open = calls.open().to_vec();
    }

    /// Adds one call of `name` at `source`.
    fn add(&mut self, source: &Source, name: &str) {
        self.indexed += 1;
        *self
            .by_source
            .entry(source.clone())
            .or_default()
            .entry(name.to_string())
            .or_default() += 1;
    }

    /// Lets go of one call of `name` at `source`.
    fn forget(&mut self, source: &Source, name: &str) {
        self.indexed += 1;
        let Some(names) = self.by_source.get_mut(source) else {
            return;
        };
        if let Some(count) = names.get_mut(name) {
            *count -= 1;
            if *count == 0 {
                names.remove(name);
            }
        }
        if names.is_empty() {
            self.by_source.remove(source);
        }
    }

    /// The component the last call at `source` names, in the build's order.
    fn last(&self, source: &Source) -> Option<&str> {
        let names = self.by_source.get(source)?;
        if names.len() == 1 {
            return names.keys().next().map(String::as_str);
        }
        // A computed tag: the calls at the source name several components.
        self.runs
            .iter()
            .flat_map(|r| r.iter())
            .chain(&self.open)
            .rfind(|(at, _)| at == source)
            .map(|(_, name)| name.as_str())
    }

    /// The calls of the slide whose elements stand at `sources`.
    pub(super) fn slide<'s>(&self, sources: impl IntoIterator<Item = &'s Source>) -> SlideCalls {
        let mut out = BTreeMap::new();
        for source in sources {
            if out.contains_key(source) {
                continue;
            }
            let (Some(names), Some(last)) = (self.by_source.get(source), self.last(source)) else {
                continue;
            };
            out.insert(
                source.clone(),
                Called {
                    last: last.to_string(),
                    all: names.keys().cloned().collect(),
                },
            );
        }
        SlideCalls(out)
    }

    /// How many calls were indexed or let go so far: an edit of one slide adds the calls of
    /// the runs it made and lets go of those it replaced, whatever the deck's size.
    pub(super) fn indexed(&self) -> u64 {
        self.indexed
    }
}

/// The components called at one source.
#[derive(Debug, Clone, PartialEq)]
struct Called {
    /// The one the last call names.
    last: String,
    /// Every one named there.
    all: BTreeSet<String>,
}

/// The library calls at the sources one slide's elements stand at.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct SlideCalls(BTreeMap<Source, Called>);

impl SlideCalls {
    /// The component the last call at `source` names.
    pub(super) fn last(&self, source: &Source) -> Option<&str> {
        self.0.get(source).map(|c| c.last.as_str())
    }

    /// Every component called at `source`.
    pub(super) fn all(&self, source: &Source) -> impl Iterator<Item = &str> {
        self.0
            .get(source)
            .into_iter()
            .flat_map(|c| c.all.iter().map(String::as_str))
    }
}
