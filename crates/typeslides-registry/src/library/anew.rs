//! The expansion of the children of the root an edit wrote otherwise, every other child being
//! the one the last build expanded ([`Expansions::reexpanded`]).

use std::collections::HashSet;
use std::sync::Arc;

use typecore_registry::Diagnostic;
use typecore_registry::node::{Child, ElementPath, Node, PathMap, Shared};
use typecore_registry::steps::yield_now;

use super::pins::Pins;
use super::{
    Expanding, Expansions, Found, KeptExpansion, Made, Previous, Scope, Taken, WholeChild, keepable,
};
use crate::Registry;
use crate::anew::{ChildAnew, Swap};
use crate::deck_components::DeckComponents;
use crate::lint::{WrittenMemo, put_runs};
use crate::structure::{Rewritten, StructureRead, StructureReads};

/// What a child of the root written otherwise expands to, beside what is kept of it.
pub(crate) struct Reexpanded {
    /// What it expands to.
    pub(crate) inner: Shared,
    /// What checking its children and theirs finds, and what expanding them finds, by the runs
    /// an edit changes: all of a slide's, and of a section those of each changed slide.
    pub(crate) checks: Vec<Swap<Diagnostic>>,
    pub(crate) findings: Vec<Swap<Diagnostic>>,
    fresh: Fresh,
    /// The memo its expansion ran with: the entries it kept by path and the work it counted.
    ran: Expansions,
}

/// What is kept of a child of the root expanded again.
enum Fresh {
    /// Of a slide, all of it.
    Slide(Made),
    /// Of a section, the expansions of its changed slides.
    Section(Vec<SlideAnew>),
}

/// The expansion of a changed slide of a section, by the slide's place in it.
type SlideAnew = (usize, (ElementPath, KeptExpansion));

/// What the last build kept of a slide, out of its memo for the slide's next expansion.
struct Held {
    /// The expansions of its children, by path.
    kept: PathMap<KeptExpansion>,
    checks: Vec<Diagnostic>,
    findings: Vec<Diagnostic>,
}

impl Reexpanded {
    /// What its expansions read of the deck structure.
    fn reads(&self) -> impl Iterator<Item = &StructureReads> {
        let (whole, loose, section): (&[_], _, &[_]) = match &self.fresh {
            Fresh::Slide(Made::Whole(whole)) => (&whole.entries, None, &[]),
            Fresh::Slide(Made::Loose(loose)) => (&[], Some(&loose.reads), &[]),
            Fresh::Section(slides) => (&[], None, slides),
        };
        let whole = whole.iter().map(|(_, entry)| &entry.reads);
        let section = section.iter().map(|(_, (_, entry))| &entry.reads);
        let kept = self.ran.kept.values().map(|entry| &entry.reads);
        whole.chain(section).chain(kept).chain(loose)
    }
}

/// The keys of the slides whose number and title `reads` answered with.
fn titled(reads: &StructureReads) -> impl Iterator<Item = &String> {
    reads.reads().iter().filter_map(|(read, _)| match read {
        StructureRead::Slide(key) => Some(key),
        _ => None,
    })
}

/// The findings `of` reads of each slide of `slides`, beside those of the slide `held`, the
/// section the last build expanded, has at its place.
fn swaps(
    held: &WholeChild,
    slides: &[SlideAnew],
    of: fn(&KeptExpansion) -> &Vec<Diagnostic>,
) -> Vec<Swap<Diagnostic>> {
    slides
        .iter()
        .map(|(at, (_, now))| Swap {
            was: held
                .entries
                .get(*at)
                .map(|(_, was)| of(was).clone())
                .unwrap_or_default(),
            is: of(now).clone(),
        })
        .collect()
}

impl Expansions {
    /// Whether the last build expanded a tree to its end, whose root had `count` children, with
    /// the records of `deck`.
    pub(crate) fn follows(&self, count: usize, deck: Option<&DeckComponents>) -> bool {
        let print = deck.into_iter().flat_map(|d| {
            d.iter()
                .filter_map(|component| d.fingerprint(&component.tag))
        });
        self.structure.is_some()
            && self.settings.is_some()
            && self.whole.len() == count
            && self.print.iter().copied().eq(print)
    }

    /// The slides of the deck that stand otherwise under `anew`, a child of the root, each with
    /// what it holds now ([`StructureMemo::rewritten`](crate::structure::StructureMemo)).
    pub(crate) fn rewritten(
        &self,
        registry: &Registry,
        anew: &ChildAnew,
    ) -> Option<Vec<Rewritten>> {
        let structure = self.structure.as_ref()?;
        structure.rewritten(registry, anew.at, &Child::Node(anew.now.clone()))
    }

    /// The library versions the last build's deck pins.
    pub(crate) fn pins(&self) -> Option<&Pins> {
        self.settings.as_ref().map(|(_, pins)| pins)
    }

    /// The position in the deck of the slide that stands at `place` in the root's child at
    /// `at`, a section, or that is this child, at place 0.
    pub(crate) fn slide_at(&self, at: usize, place: usize) -> Option<usize> {
        self.structure.as_ref()?.slide_at(at, place)
    }

    /// Whether `slide`, one that stands otherwise under an edited child, changed its title,
    /// which the deck structure answers with; `None` with no structure kept.
    pub(crate) fn retitled(&self, slide: &Rewritten) -> Option<bool> {
        Some(self.structure.as_ref()?.retitled(slide))
    }

    /// The key of the slide at `index` in the deck structure the last build gathered.
    pub(crate) fn slide_key(&self, index: usize) -> Option<&str> {
        let slide = self.structure.as_ref()?.structure.slides.get(index)?;
        Some(&slide.key)
    }

    /// Expands `anew`, a child of `root`, taking the expansion of each child of it written as
    /// it was, in the deck structure, the palettes and the pins of the last build. What is kept
    /// of a slide leaves this memo for the expansion to take from, so a build given up after
    /// this expands that slide afresh. `None` where the last build kept nothing of it to go on
    /// from. Run in steps (`typecore_registry::steps`): it yields after each grandchild of the
    /// root it expands afresh.
    pub(crate) async fn reexpanded(
        &mut self,
        registry: &Registry,
        root: &Node,
        anew: &ChildAnew,
        deck: Option<&DeckComponents>,
    ) -> Option<Reexpanded> {
        let slide = match anew.section() {
            true => None,
            false => Some(self.taken_from(anew)?),
        };
        let (was, kept) = match slide {
            Some(held) => (Some((held.checks, held.findings)), held.kept),
            None => (None, PathMap::default()),
        };
        let (palettes, pins) = self.settings.as_ref()?;
        let structure = &self.structure.as_ref()?.structure;
        let scope = Scope::of(palettes, structure, deck, pins).entering(root);
        let unchanged = WrittenMemo::of_child(anew);
        let mut ran = Expansions::default();
        let mut under_way = Expanding {
            previous: Previous {
                kept,
                unchanged: &unchanged,
                repointed: 0,
                replaced: Vec::new(),
            },
            taken: Taken::default(),
            kept: &mut ran,
            found: Found::default(),
            shared: &|_| false,
        };
        let (inner, checks, findings, fresh) = match was {
            Some((checks, findings)) => {
                let (inner, made) = registry
                    .expand_root_child(&anew.now, true, &mut under_way, scope)
                    .await;
                let found = std::mem::take(&mut under_way.found);
                let swap = |was, is| vec![Swap { was, is }];
                (
                    inner,
                    swap(checks, found.checks),
                    swap(findings, found.expansions),
                    Fresh::Slide(made),
                )
            }
            None => {
                let held = self.whole.get(anew.at)?.as_ref()?;
                let (inner, slides) = registry
                    .reexpanded_section(held, anew, &mut under_way, scope)
                    .await?;
                (
                    inner,
                    swaps(held, &slides, |e| &e.checks),
                    swaps(held, &slides, |e| &e.findings),
                    Fresh::Section(slides),
                )
            }
        };
        let previous = under_way.previous;
        let (repointed, replaced) = (previous.repointed, previous.left());
        ran.repointed += repointed;
        ran.replaced = replaced;
        Some(Reexpanded {
            inner,
            checks,
            findings,
            fresh,
            ran,
        })
    }

    /// What the last build kept of the slide `anew` was, taken out.
    fn taken_from(&mut self, anew: &ChildAnew) -> Option<Held> {
        if let Some(whole) = self.whole.get_mut(anew.at)?.take() {
            self.under_whole -= whole.entries.len();
            return Some(Held {
                kept: whole.entries.into_iter().collect(),
                checks: whole.checks,
                findings: whole.findings,
            });
        }
        let loose = self.loose.remove(&anew.at)?;
        let mut kept = PathMap::default();
        for child in anew.was.children.iter() {
            if let Child::Node(g) = child
                && let Some(entry) = self.kept.remove(&g.path)
            {
                kept.insert(g.path.clone(), entry);
            }
        }
        Some(Held {
            kept,
            checks: loose.checks,
            findings: loose.findings,
        })
    }

    /// Whether an expansion kept here, or one of `again`, answers with the title of a slide
    /// `keys` names.
    pub(crate) fn read_titles_of<'a>(
        &mut self,
        keys: &HashSet<String>,
        again: impl IntoIterator<Item = &'a Reexpanded>,
    ) -> bool {
        if keys.is_empty() {
            return false;
        }
        let (whole, kept, loose) = (&self.whole, &self.kept, &self.loose);
        let read = self.titles_read.get_or_insert_with(|| {
            let entries = whole
                .iter()
                .flatten()
                .filter(|w| w.reads_structure)
                .flat_map(|w| w.entries.iter().map(|(_, e)| &e.reads));
            entries
                .chain(kept.values().map(|e| &e.reads))
                .chain(loose.values().map(|l| &l.reads))
                .flat_map(titled)
                .cloned()
                .collect()
        });
        for again in again {
            read.extend(again.reads().flat_map(titled).cloned());
        }
        keys.iter().any(|key| read.contains(key))
    }

    /// Makes `children` of `root`, the tree they stand in, expanded again beside what is kept
    /// here ([`Expansions::reexpanded`]), and `slides`, the slides that stand otherwise under
    /// them ([`Expansions::rewritten`]), part of it, as a build of the whole tree would leave
    /// them.
    pub(crate) fn take(
        &mut self,
        root: &Node,
        children: Vec<(&ChildAnew, Reexpanded)>,
        slides: Vec<Rewritten>,
    ) {
        if let Some(structure) = self.structure.as_mut() {
            structure.commit(root, slides);
        }
        // Every other expansion stands.
        self.reused += self.held() as u64;
        self.replaced.clear();
        for (anew, again) in children {
            if let Some(read) = self.titles_read.as_mut() {
                read.extend(again.reads().flat_map(titled).cloned());
            }
            let Reexpanded {
                inner,
                checks,
                findings,
                fresh,
                mut ran,
            } = again;
            match fresh {
                Fresh::Slide(Made::Whole(whole)) => {
                    self.under_whole += whole.entries.len();
                    self.whole[anew.at] = Some(whole);
                }
                Fresh::Slide(Made::Loose(loose)) => {
                    self.loose.insert(anew.at, loose);
                    ran.keep_under(&inner);
                    let kept = std::mem::take(&mut ran.kept).into_iter();
                    self.kept.extend(kept.filter(|(_, k)| k.expanded.is_some()));
                }
                Fresh::Section(slides) => {
                    // The changed slides were counted as standing above.
                    self.reused -= slides.len() as u64;
                    if let Some(whole) = self.whole.get_mut(anew.at).and_then(Option::as_mut) {
                        let before = whole.take(inner, slides, checks, findings);
                        self.replaced.extend(before);
                    }
                }
            }
            self.replaced.append(&mut ran.replaced);
            self.expanded += ran.expanded;
            self.reused += ran.reused;
            self.moved += ran.moved;
            self.visited += ran.visited;
            self.repointed += ran.repointed;
        }
    }
}

impl WholeChild {
    /// Makes `slides`, the changed ones of this section, part of it: it expands to `inner`, and
    /// `checks` and `findings` are the runs of its findings they change. Answers the expansions
    /// they stand in place of.
    fn take(
        &mut self,
        inner: Shared,
        slides: Vec<SlideAnew>,
        checks: Vec<Swap<Diagnostic>>,
        findings: Vec<Swap<Diagnostic>>,
    ) -> Vec<Arc<KeptExpansion>> {
        self.inner = inner;
        let facts = Arc::make_mut(&mut self.facts);
        let mut replaced = Vec::with_capacity(slides.len());
        for (at, slide) in slides {
            let (_, entry) = &slide;
            facts[at] = entry.facts.clone();
            self.reads_structure |= !entry.reads.is_empty();
            let (_, before) = std::mem::replace(&mut self.entries[at], slide);
            replaced.push(Arc::new(before));
        }
        let (own, entries) = (&self.own, &self.entries);
        put_runs(&mut self.checks, checks, || {
            let slides = entries.iter().flat_map(|(_, e)| &e.checks);
            own.iter().chain(slides).cloned().collect()
        });
        put_runs(&mut self.findings, findings, || {
            let slides = entries.iter().flat_map(|(_, e)| &e.findings);
            slides.cloned().collect()
        });
        replaced
    }
}

impl Registry {
    /// `anew`, a section, with its changed slides expanded in `scope`, the root's, each beside
    /// the expansion `held`, what the last build kept of the section, holds of it: what it
    /// expands to and the expansions of the changed slides. `None` where one does not expand or
    /// is not kept. It yields after each of them.
    async fn reexpanded_section(
        &self,
        held: &WholeChild,
        anew: &ChildAnew,
        under_way: &mut Expanding<'_>,
        scope: Scope<'_>,
    ) -> Option<(Shared, Vec<SlideAnew>)> {
        let mut inner = Node::clone(&held.inner);
        if inner.children.len() != held.entries.len() {
            return None;
        }
        let inside = scope.entering(&anew.now);
        let Expanding {
            previous,
            taken,
            kept,
            found,
            ..
        } = under_way;
        let mut fresh = Vec::with_capacity(anew.changed.len());
        for &(at, _) in &anew.changed {
            let slide = anew.child(at)?;
            if self.is_drawn(slide) || !keepable(slide) {
                return None;
            }
            let (path, entry) = held.entries.get(at)?;
            previous.kept.insert(path.clone(), entry.clone());
            let expanded = self.expand_kept(slide, previous, taken, kept, found, inside)?;
            let mut entry = kept.kept.remove(&slide.path)?;
            entry.expanded = Some(expanded.clone());
            inner.children[at] = Child::from(expanded);
            fresh.push((at, (path.clone(), entry)));
            yield_now().await;
        }
        // They are copies: `held` holds the entries themselves until its slides are replaced.
        previous.replaced.clear();
        Some((Shared::from(inner), fresh))
    }
}
