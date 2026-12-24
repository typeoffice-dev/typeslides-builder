//! The written-tree walks of the children of the root an edit wrote otherwise, every other
//! child being the one the last build walked ([`WrittenMemo::rewalked`]).

use std::sync::Arc;

use typecore_registry::Runs;
use typecore_registry::authored::{NumberEdit, NumberIndex};
use typecore_registry::diagnostic::Diagnostic;
use typecore_registry::node::{Shared, Source};
use typecore_registry::profile::Profiles;
use typecore_registry::steps::yield_now;

use super::{KeptChild, Written, WrittenMemo};
use crate::Registry;
use crate::anew::{ChildAnew, Swap};
use crate::library::versions::ContractUse;

/// A run of a list a build shares, as the last build had it and as this one has it.
type Rerun<T> = (Arc<[T]>, Arc<[T]>);

/// Runs by place among a child's runs.
type Placed<T> = Vec<(usize, T)>;

/// What the walks found of one child of the root written otherwise.
pub(crate) struct Rewalked {
    /// What they found of the child itself; `None` for a section, whose own element stands.
    own: Option<Written>,
    /// What they found of its changed children, by place.
    found: Vec<(usize, Written)>,
    /// The findings under it, by the runs an edit changes: all of a slide's, itself included,
    /// and of a section those of each changed slide.
    pub(crate) units: Vec<Swap<Diagnostic>>,
    pub(crate) convenience: Vec<Swap<Diagnostic>>,
    /// The runs of its library calls and contract uses that changed, by place among its runs.
    calls: Placed<Rerun<(Source, String)>>,
    uses: Placed<Rerun<ContractUse>>,
}

impl Rewalked {
    /// The runs of its library calls that changed.
    pub(crate) fn calls(&self) -> impl Iterator<Item = &Rerun<(Source, String)>> {
        self.calls.iter().map(|(_, run)| run)
    }

    /// The runs of its contract uses that changed.
    pub(crate) fn uses(&self) -> impl Iterator<Item = &Rerun<ContractUse>> {
        self.uses.iter().map(|(_, run)| run)
    }
}

/// The findings `of` reads that `anew` holds otherwise, by run: of a slide everything found of
/// it, `own` being what was found of the slide itself, and of a section what was found of each
/// changed slide.
fn swaps(
    anew: &ChildAnew,
    kept: &KeptChild,
    was: &[Diagnostic],
    own: Option<&Written>,
    found: &[(usize, Written)],
    of: fn(&Written) -> &Vec<Diagnostic>,
) -> Vec<Swap<Diagnostic>> {
    match own {
        Some(own) => {
            let all = std::iter::once(own).chain(anew.records(&kept.found, found));
            vec![Swap {
                was: was.to_vec(),
                is: all.flat_map(of).cloned().collect(),
            }]
        }
        None => found
            .iter()
            .map(|(at, now)| Swap {
                was: kept.found.get(*at).map(of).cloned().unwrap_or_default(),
                is: of(now).clone(),
            })
            .collect(),
    }
}

impl WrittenMemo {
    /// The walk of a tree whose one child of the root written otherwise is `anew`, for the
    /// expansion of that child to ask which of a slide's elements stand as they stood. The
    /// slides of a section are not asked for: those of `anew` are the changed ones.
    pub(crate) fn of_child(anew: &ChildAnew) -> WrittenMemo {
        let mut memo = WrittenMemo {
            builds: 1,
            ..WrittenMemo::default()
        };
        memo.changed.insert(anew.now.path.clone());
        if !anew.section() {
            memo.unchanged = anew.unchanged();
        }
        memo
    }

    /// Whether what the last build walked is what a build of `count` children of the root with
    /// `profiles` starts from: it was walked to its end with the same profiles, every child is
    /// kept and no two grandchildren share a path.
    pub(crate) fn follows(&self, count: usize, profiles: &Profiles) -> bool {
        self.profiles.as_ref() == Some(profiles)
            && self.slots.len() == count
            && self.shared.is_empty()
    }

    /// The root's child at `at` as the last build walked it.
    pub(crate) fn walked_child(&self, at: usize) -> Option<&Shared> {
        self.slots.get(at)?.as_ref().map(|kept| &kept.child)
    }

    /// The numbers stated under the root, as the last build left them.
    pub(crate) fn index(&self) -> &Arc<NumberIndex> {
        &self.index
    }

    /// Walks what `anew`, a child of the root, holds otherwise, changing nothing here. `None`
    /// where the last build kept nothing of the child. Run in steps
    /// (`typecore_registry::steps`): it yields after each grandchild it walks.
    pub(crate) async fn rewalked(
        &self,
        registry: &Registry,
        anew: &ChildAnew,
        profiles: &Profiles,
    ) -> Option<Rewalked> {
        let kept = self.slots.get(anew.at)?.as_ref()?;
        let own = (!anew.section()).then(|| {
            let mut own = Written::default();
            registry.own_written(&anew.now, profiles, &mut own);
            own
        });
        let mut found = Vec::with_capacity(anew.changed.len());
        for &(at, _) in &anew.changed {
            let mut written = Written::default();
            registry.walk_written(anew.child(at)?, profiles, &mut written);
            found.push((at, written));
            yield_now().await;
        }
        let own_now = own.as_ref();
        let calls = fresh_runs(anew, kept, own_now, &found, |w| &w.calls);
        let uses = fresh_runs(anew, kept, own_now, &found, |w| &w.uses);
        Some(Rewalked {
            calls: reruns(&kept.calls, calls)?,
            uses: reruns(&kept.uses, uses)?,
            units: swaps(anew, kept, &kept.units, own_now, &found, |w| &w.units),
            convenience: swaps(anew, kept, &kept.convenience, own_now, &found, |w| {
                &w.convenience
            }),
            own,
            found,
        })
    }

    /// The numbers index with what the changed children state now, held apart from it.
    pub(crate) fn renumbered(&self, children: &[(ChildAnew, Rewalked)]) -> NumberEdit {
        let was = children.iter().flat_map(|(anew, _)| {
            let kept = self.slots.get(anew.at).and_then(Option::as_ref);
            kept.into_iter().flat_map(|kept| {
                let section = anew.section();
                let own = (!section).then_some(&kept.own);
                // The changed slides of a section, or every element of a slide.
                let changed = anew.changed.iter().filter_map(|(_, was)| *was);
                let (one, all) = match section {
                    true => (Some(changed.filter_map(|at| kept.found.get(at))), None),
                    false => (None, Some(&kept.found)),
                };
                own.into_iter()
                    .chain(one.into_iter().flatten())
                    .chain(all.into_iter().flatten())
                    .flat_map(|w| &w.numbers)
            })
        });
        let is = children.iter().flat_map(|(anew, rewalked)| {
            let kept = self.slots.get(anew.at).and_then(Option::as_ref);
            kept.into_iter().flat_map(|kept| {
                let (one, all) = match anew.section() {
                    true => (Some(rewalked.found.iter().map(|(_, w)| w)), None),
                    false => (None, Some(anew.records(&kept.found, &rewalked.found))),
                };
                rewalked
                    .own
                    .iter()
                    .chain(one.into_iter().flatten())
                    .chain(all.into_iter().flatten())
                    .flat_map(|w| &w.numbers)
            })
        });
        self.index.edit(was, is)
    }

    /// Makes `children`, walked beside what is kept here ([`WrittenMemo::rewalked`]), and
    /// `numbers`, the edit of the index they gave ([`WrittenMemo::renumbered`]), part of it, as
    /// a build of the whole tree would leave them.
    pub(crate) fn take(&mut self, children: Vec<(&ChildAnew, Rewalked)>, numbers: NumberEdit) {
        Arc::make_mut(&mut self.index).apply(numbers);
        for (anew, rewalked) in children {
            self.compared += 1;
            let Some(kept) = self.slots.get_mut(anew.at).and_then(Option::as_mut) else {
                continue;
            };
            kept.child = anew.now.clone();
            if anew.same() {
                continue;
            }
            // A section's slides are told apart by the nodes they are, a slide's elements one
            // by one.
            self.visited += match anew.section() {
                true => anew.changed.len(),
                false => anew.now.children.len(),
            } as u64;
            self.walked += rewalked.found.len() as u64;
            if let Some(own) = rewalked.own {
                kept.own = own;
            }
            anew.put(&mut kept.found, rewalked.found);
            for (at, (_, run)) in rewalked.calls {
                kept.calls[at] = run;
            }
            for (at, (_, run)) in rewalked.uses {
                kept.uses[at] = run;
            }
            let (own, found) = (&kept.own, &kept.found);
            let all = || std::iter::once(own).chain(found);
            put_runs(&mut kept.units, rewalked.units, || {
                all().flat_map(|w| &w.units).cloned().collect()
            });
            put_runs(&mut kept.convenience, rewalked.convenience, || {
                all().flat_map(|w| &w.convenience).cloned().collect()
            });
        }
    }
}

/// Puts the runs `swaps` into `list`, a child's findings in order, or takes `all`, the findings
/// gathered from every record, where the place of one cannot be told.
pub(crate) fn put_runs(
    list: &mut Vec<Diagnostic>,
    swaps: Vec<Swap<Diagnostic>>,
    all: impl FnOnce() -> Vec<Diagnostic>,
) {
    let put = swaps.into_iter().all(|swap| swap.put(list));
    if !put {
        *list = all();
    }
}

/// The runs of the items `of` reads that `anew` holds otherwise: a slide's one run, from what
/// the walks found of the slide itself (`own`) and of all its elements, and of a section the
/// runs of its changed slides, which follow its own by place.
fn fresh_runs<T: Clone>(
    anew: &ChildAnew,
    kept: &KeptChild,
    own: Option<&Written>,
    found: &[(usize, Written)],
    of: fn(&Written) -> &Runs<T>,
) -> Placed<Arc<[T]>> {
    match own {
        Some(own) => {
            let all = std::iter::once(own).chain(anew.records(&kept.found, found));
            vec![(0, all.flat_map(|w| of(w).iter().cloned()).collect())]
        }
        None => found
            .iter()
            .map(|(at, w)| (at + 1, of(w).iter().cloned().collect()))
            .collect(),
    }
}

/// Each of `fresh`, runs by place, beside the run `kept` holds there; those that hold what
/// theirs held are left out. `None` where `kept` has no run at a place.
fn reruns<T: PartialEq>(kept: &[Arc<[T]>], fresh: Placed<Arc<[T]>>) -> Option<Placed<Rerun<T>>> {
    let mut out = Vec::new();
    for (at, run) in fresh {
        let was = kept.get(at)?;
        if *was != run {
            out.push((at, (Arc::clone(was), run)));
        }
    }
    Some(out)
}
