//! Slides and masters kept from the build before, for the next build to take again.
//!
//! A slide's part, its layout plan and the findings its build reported depend on its node in
//! the expanded tree, its key (the JSX key, or `slide<n>` from its index for a slide with
//! none), what the layout it names gives it (its slide-root container props and its
//! placeholders), the deck's preserved files,
//! what else its build read of the deck ([`DeckReads`]), the lint profiles of the modules its
//! elements were written in and the answers the unit rule was given when it asked whether a
//! number is stated at a source (any element written there may state it, on this slide or
//! another). A slide is
//! looked for in the last build by its key, so a slide inserted, removed or moved before it
//! leaves it to be taken, at its new index. A slide whose inputs equal the last build's is
//! taken from that build: a module whose profile changed builds again the slides with an
//! element written in it, and no other.
//!
//! The node is compared apart from where it was written. A node whose positions moved (a
//! line added above the call that built it, a slide inserted before it in a mapped list)
//! builds to the same part, so it is taken with its findings, shape sites and plan keys moved
//! to where the same elements stand now ([`Moves`]). A part whose build read a position into
//! what it wrote (a SmartArt with no key takes its identity from where it was written) or
//! whose findings carry a fix (whose edits name columns of the text) is built again when its
//! positions moved.
//!
//! What a slide build adds to the parts the deck shares (chart, extended chart and diagram
//! parts, tag lists, comment authors) is kept with the slide and added again when it is
//! taken, in slide order as the build adds it: the parts go after those of the slides before
//! it, the slide's references to them are renumbered by how far they moved, its comment
//! authors are asked for again, and its legacy comments take their author's ID and next
//! index again. A slide whose parts moved is built again when it has findings, which name
//! a part with no key by its index (`chart:2: ...`), or when its node names a part by number
//! itself (`chart:2`), since neither is renumbered.
//!
//! The checks over the built deck keep what they found of each slide with it: the morph
//! names its part holds and whether its transition is a morph, which depend on the part
//! alone, and the findings on its layout and placeholders, which depend on the part and on
//! the masters. A slide taken from the build before is checked from what it kept, its
//! placeholders too when every master was taken; morph names are paired over the whole deck
//! from the kept names.
//!
//! The links of each part to custom shows are kept with it and checked in every build, since the
//! deck's custom shows are no input of the part.
//!
//! A master is kept the same way, by its index, with its slide layouts, what each layout gives
//! the slides on it and its theme's site; it is built
//! again when its inputs changed, when the layout ids defined before it changed (a duplicate
//! id is reported on the later layout), or when the shared parts before it moved.
//!
//! Bound: one kept slide per slide and one kept master per master of the last build, each
//! with the parts it added, one expansion and one record of the written-tree walks per
//! grandchild of the last build's root ([`Expansions`], [`WrittenMemo`]), the slide table
//! of the last build, one entry per slide ([`SlideTable`]), the comment index of the last build, one
//! entry per comment element and slide ([`CommentIndex`]), and what computed each corrected
//! picture of the last build, one identity per picture and the bytes of the most recently used
//! ones, at most [`BAKE_BUDGET`] beside the one used last ([`Bakes`]).

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use typecore_model::relationship::ProductTarget;

pub(super) mod patch;

use super::checks::Checks;
use super::index::Outside;
use super::resite::Moves;
use super::*;
use crate::deck_components::DeckComponents;
use crate::kinds::{MASTER, SLIDE};
use crate::library::Expansions;
use crate::lint::WrittenMemo;
use crate::structure::DeckStructure;
use crate::tags;
use typecore_registry::node::{ElementPath, Shared};
use typecore_registry::profile::Profile;
use typecore_registry::sites::UnitTable;
use typecore_registry::{Bakes, BuildProgress, Replaced};

/// What the last build kept of each slide and master.
#[derive(Debug, Clone, Default)]
pub struct SlideMemo {
    /// Each slide of the last build by index, or none where it was not kept.
    slides: Vec<Option<Kept>>,
    /// Each master of the last build by index.
    masters: Vec<Option<KeptMaster>>,
    /// The slides kept of the build before the last that the last build took nothing from
    /// ([`SlideMemo::hold_replaced`]).
    replaced: Vec<Arc<Kept>>,
    /// The layout ids of the last build's masters, in order.
    layouts: Vec<String>,
    /// The expansions of the last build's slides and of the other grandchildren of its root.
    expansions: Expansions,
    /// What the walks over the written tree found under each grandchild of the last build's
    /// root.
    written: WrittenMemo,
    /// The preserved files the last build read.
    preserved: Arc<BTreeMap<String, String>>,
    /// The deck's components the last build expanded with.
    components: Option<Arc<DeckComponents>>,
    /// The questions the unit rule asked for the parts of the last build that are neither a
    /// slide nor a master, with their answers.
    asked: Vec<(Source, f64, bool)>,
    /// By source, the slides that asked for a number stated there, gathered when an edit first
    /// changes an answer beside the slides it wrote and dropped by a build of the whole tree. A
    /// slide built again since may ask at a source it stands under no more.
    asking: Option<HashMap<Source, BTreeSet<usize>>>,
    /// For each slide of the last build, the index it was taken from in the build before.
    taken: Vec<Option<usize>>,
    /// The slide table of the last build, taken again while no slide changes its index, key
    /// or listing element.
    table: Option<Arc<UnitTable>>,
    /// The masters' runs of the last build and the parts outside the slides they were held
    /// under, taken again while every master's run is the one the last build held.
    outside: Option<Outside>,
    /// The corrected pictures the builds computed, for the next build to take again.
    bakes: Bakes,
    /// The comment elements of the last build's slides, for the next build to change where
    /// it builds or moves a slide.
    comment_index: CommentIndex,
    /// How many of the last build's slides hold ink and comments, for the next build to
    /// change where it builds a slide again or drops one.
    tally: SlideTally,
    /// The deck's listed comment authors of the last build, taken again while the list stands
    /// as it was, so that a kept slide checks its authors by pointer.
    listed_authors: Option<Arc<ListedAuthors>>,
    /// Slides built so far.
    pub built: u64,
    /// Slides taken from the build before so far.
    pub reused: u64,
    /// Slides compared with what the build before kept of them so far: looked up by key and
    /// checked node, layout root and inputs one by one. A slide standing at its index as
    /// before, whose node the expansion took from the build before, is taken without the
    /// comparison and is not counted.
    pub compared: u64,
    /// Slides taken so far whose positions moved.
    pub moved: u64,
    /// Masters built so far.
    pub masters_built: u64,
    /// Masters taken from the build before so far.
    pub masters_reused: u64,
    /// Comment authors resolved by name so far: those of the slides built; a kept slide asks
    /// again for the authors it resolved.
    pub authors_resolved: u64,
    /// Slides checked over the built deck so far, and those whose checks were taken.
    pub checked: u64,
    pub checks_reused: u64,
    /// Slides looked at one by one so far, built, compared or taken where they stand: every
    /// slide by a build of the whole tree, and by one that follows an edit the slides it
    /// wrote.
    pub slides_visited: u64,
    /// Builds that followed an edit so far, meeting no other slide ([`patch_deck_stepping`]).
    pub patched: u64,
    /// Where the builds count the slides they build or take over, while an owner follows them.
    progress: Option<Arc<BuildProgress>>,
}

impl SlideMemo {
    /// Counts the slides the builds from now on make into `progress`, or into nothing (`None`):
    /// one count a slide of the deck, kept or built again.
    pub fn set_progress(&mut self, progress: Option<Arc<BuildProgress>>) {
        self.progress = progress;
    }

    /// A memo of its own that starts from this one's last build, for the builds of a copy of the
    /// deck beside it: the slides and masters are shared, and the corrected pictures are a fork of
    /// this one's ([`Bakes::fork`]).
    #[must_use]
    pub fn fork(&self) -> Self {
        SlideMemo {
            bakes: self.bakes.fork(),
            progress: None,
            ..self.clone()
        }
    }

    /// Hands `replaced` what the last build took nothing from of what the build before it kept:
    /// its slides, and the expansions of its root's grandchildren. An edit of every slide leaves
    /// as many as the deck has, to be freed between other work rather than in the build.
    pub fn hold_replaced(&mut self, replaced: &mut Replaced) {
        replaced.list(&std::mem::take(&mut self.replaced), &[], None);
        self.expansions.hold_replaced(replaced);
    }

    /// The corrected pictures the builds computed: those remembered for the next build to take
    /// again ([`Bakes::held`]) and how many were computed so far ([`Bakes::computed`]).
    pub fn bakes(&self) -> &Bakes {
        &self.bakes
    }

    /// The slides kept.
    pub fn held(&self) -> usize {
        self.slides.iter().flatten().count()
    }

    /// For each slide of the last build, the index of the build before it that the slide was
    /// taken from, or `None` where it was built: such a slide is the part that build made of
    /// it, its chart, extended chart, diagram and tag references renumbered where the parts
    /// before it moved, and its shape sites and plan keys moved with its positions. Empty
    /// after a build that did not finish and after one that followed an edit, which tells the
    /// slides it built itself ([`DeckPatch::slides`]).
    pub fn taken(&self) -> &[Option<usize>] {
        &self.taken
    }

    /// The masters kept.
    pub fn held_masters(&self) -> usize {
        self.masters.iter().flatten().count()
    }

    /// The expansions of root grandchildren kept.
    pub fn held_expansions(&self) -> usize {
        self.expansions.held()
    }

    /// Root grandchildren whose written tree was walked by the lint rules that read it, so
    /// far; the others' findings were taken from the build before.
    pub fn walked(&self) -> u64 {
        self.written.walked
    }

    /// Whether the last build wrote the root grandchild at `path` as the build before it
    /// did, positions included.
    pub fn unchanged(&self, path: &ElementPath) -> bool {
        self.written.same(path)
    }

    /// Children of the root the written-tree walks compared node by node with the child the
    /// build before kept, so far: an edited child, or every child of a tree evaluated anew.
    pub fn compared(&self) -> u64 {
        self.written.compared
    }

    /// Root grandchildren visited one by one so far by the written-tree walks and the
    /// expansions; a child of the root taken whole visits none of its grandchildren.
    pub fn visited(&self) -> u64 {
        self.written.visited + self.expansions.visited
    }

    /// Whether the last build wrote the element child of its root at `at` (counted among the
    /// element children alone) as the build before it did, every grandchild under it
    /// included.
    pub fn unchanged_child(&self, at: usize) -> bool {
        self.written.same_child(at)
    }

    /// Where the element child of the last build's root at `at` stood among the element
    /// children of the build before's root, when the build found a child kept for it: what a
    /// step keeps in the order of the root's children is found there.
    pub fn child_from(&self, at: usize) -> Option<usize> {
        self.written.child(at).from
    }

    /// Children of the root sought by path among the children the build before kept, so far:
    /// every child of a root whose children do not stand where the children kept stood (a
    /// slide added, removed or moved).
    pub fn children_sought(&self) -> u64 {
        self.written.sought
    }

    /// The builds walked so far, which tells one build from the next.
    pub fn builds(&self) -> u64 {
        self.written.builds
    }

    /// Kept expansions of root grandchildren that took the grandchild written now as their
    /// written node in place of an equal one of a tree evaluated before, so far.
    pub fn expansions_repointed(&self) -> u64 {
        self.expansions.repointed
    }

    /// The deck structure the last build expanded its library components with, `None` before
    /// the first build. A build that failed leaves the structure of its own tree here.
    pub fn structure(&self) -> Option<&DeckStructure> {
        self.expansions.structure()
    }

    /// Root grandchildren (slides, slide layouts) expanded, taken from the build before, and
    /// taken with their positions moved, so far.
    pub fn expansions(&self) -> (u64, u64, u64) {
        (
            self.expansions.expanded,
            self.expansions.reused,
            self.expansions.moved,
        )
    }
}

/// What a part's build read of the deck besides its node, each as the deck stated it; none for
/// what it did not read.
#[derive(Debug, Clone, Default)]
pub(super) struct DeckReads {
    /// The slide size in EMU, which a narration's picture is placed by.
    pub(super) slide_size: Option<(i64, i64)>,
    /// The language of text that states none, which tells apart the words an effect plays by.
    pub(super) language: Option<StatedLanguage>,
}

/// The language a deck states for text that states none, if it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct StatedLanguage(pub(super) Option<String>);

/// One slide as its build left it, with what it was built from.
#[derive(Debug, Clone)]
pub(super) struct Kept {
    /// The node it was built from, shared with the tree of the build that met it.
    node: Shared,
    /// Where the slide was written, as the deck's sites hold it.
    site: Arc<Site>,
    /// What its layout gave it.
    layout: Option<LayoutGives>,
    inputs: Inputs,
    /// The slide as the last build made it, before it was laid out.
    slide: Arc<Slide>,
    out: Output,
    /// The comment authors the slide asked for, in order, with the IDs they resolved to.
    authors: Arc<[AuthorCall]>,
    /// The deck's listed authors its comments' authors resolved against, when it asked for
    /// any: a slide is kept only while the list stands as it was.
    listed_authors: Option<Arc<ListedAuthors>>,
    /// The slide's legacy comments built from components: position, author, initials.
    legacy: Vec<(usize, String, String)>,
    /// Where the slide's comments were written.
    comments: CommentSites,
    /// What the checks over the built deck found of the slide, once they ran.
    checks: Option<Checks>,
}

/// One master as its build left it, with what it was built from.
#[derive(Debug, Clone)]
struct KeptMaster {
    node: Node,
    inputs: Inputs,
    /// The layout ids defined before it.
    before: Vec<String>,
    master: Master,
    /// Each of its layouts' ids with what it gives the slides on it, in order.
    layouts: Vec<(String, LayoutGives)>,
    /// Where its theme was written, by the master's unit.
    theme: Option<(PartId, Site)>,
    out: Output,
}

/// What a part's build read besides its node.
#[derive(Debug, Clone)]
struct Inputs {
    /// The profile of each module an element of the part was written in: its findings
    /// depend on them.
    profiles: Vec<(String, Option<Profile>)>,
    /// Each question the unit rule asked, whether the elements written at a source state a
    /// number, with its answer.
    numbers: Vec<(Source, f64, bool)>,
    /// Whether the build read a position into what it wrote. A finding with a fix pins its
    /// part as well: [`Moves::diagnostic`] has no move for it.
    pinned: bool,
    deck: DeckReads,
}

/// What a part's build added to the records the deck's parts share.
#[derive(Debug, Clone)]
struct Output {
    findings: Vec<Diagnostic>,
    plan: Vec<Arc<PartPlan>>,
    /// The part each plan of `plan` lays out, by its position in the deck, one each.
    plan_parts: Vec<PartRef>,
    /// Where the part's shape-tree elements were written.
    sites: Arc<[ShapeSite]>,
    /// Where the parts the build added started in the build that kept it.
    from: Counts,
    charts: Vec<Held<Chart>>,
    extended_charts: Vec<Held<ExtendedChart>>,
    diagrams: Vec<Held<Diagram>>,
    tags: Vec<p::TagList>,
    show_links: Vec<ShowLink>,
    /// Whether a finding or the node names a part by its number.
    numbered: bool,
}

/// How many of each part the deck shares a build has made so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Counts {
    pub(super) charts: usize,
    pub(super) extended_charts: usize,
    pub(super) diagrams: usize,
    pub(super) tags: usize,
}

/// How long the records a part's build adds to were before it.
struct Lengths {
    findings: usize,
    asked: usize,
    plans: usize,
    show_links: usize,
    counts: Counts,
}

/// A slide as a build has it, built or taken.
pub(super) struct MadeSlide {
    pub(super) slide: Arc<Slide>,
    pub(super) site: Arc<Site>,
    pub(super) comments: CommentSites,
    /// Where its shape-tree elements were written.
    pub(super) run: Arc<[ShapeSite]>,
}

/// The slides and masters of one build: the last build's to take from, and this build's to
/// keep.
pub(super) struct Slides<'m> {
    memo: &'m mut SlideMemo,
    /// The index of the first slide these hold, of the last build and of this one: 0 where
    /// the build makes the whole deck, the slide's own where it makes one slide again.
    first: usize,
    previous: Vec<Option<Kept>>,
    /// The index of each slide of the last build by its key, made when a slide first needs
    /// it.
    by_key: Option<HashMap<String, usize>>,
    previous_masters: Vec<Option<KeptMaster>>,
    kept: Vec<Option<Kept>>,
    masters: Vec<Option<KeptMaster>>,
    taken: Vec<Option<usize>>,
    /// The comment elements of the slides so far and of the last build's slides not met yet.
    comment_index: CommentIndex,
    /// The tally of the slides so far and of the last build's slides not met yet.
    tally: SlideTally,
    /// The layouts of this build whose content differs from the last build's, or which the
    /// last build did not have: a slide on one is checked again.
    fresh_layouts: HashSet<String>,
    /// The slides taken where they stand so far.
    stood: usize,
}

impl<'m> Slides<'m> {
    /// Starts a build that takes from `memo` the slides and masters whose inputs are
    /// unchanged.
    pub(super) fn new(memo: &'m mut SlideMemo, preserved: &Arc<BTreeMap<String, String>>) -> Self {
        memo.taken.clear();
        memo.asked.clear();
        memo.asking = None;
        memo.replaced.clear();
        // The index leaves the memo with the slides it counts, so a build that stops early
        // leaves neither.
        let comment_index = std::mem::take(&mut memo.comment_index);
        let tally = std::mem::take(&mut memo.tally);
        let (previous, previous_masters, comment_index, tally) = if memo.preserved == *preserved {
            (
                std::mem::take(&mut memo.slides),
                std::mem::take(&mut memo.masters),
                comment_index,
                tally,
            )
        } else {
            memo.slides.clear();
            memo.masters.clear();
            memo.preserved = Arc::clone(preserved);
            (
                Vec::new(),
                Vec::new(),
                CommentIndex::default(),
                SlideTally::default(),
            )
        };
        let count = previous.len();
        Slides {
            memo,
            first: 0,
            previous,
            by_key: None,
            kept: Vec::with_capacity(count),
            masters: Vec::new(),
            taken: Vec::with_capacity(count),
            comment_index,
            tally,
            previous_masters,
            fresh_layouts: HashSet::new(),
            stood: 0,
        }
    }

    /// The slides of a build that makes the slide at `index` alone again, `kept` being what the
    /// last build kept of it, and `comment_index` and `tally` those of the whole deck with that
    /// slide in it. `memo`, an empty one, counts the work.
    fn one(
        memo: &'m mut SlideMemo,
        index: usize,
        kept: Kept,
        comment_index: CommentIndex,
        tally: SlideTally,
    ) -> Self {
        Slides {
            memo,
            first: index,
            previous: vec![Some(kept)],
            by_key: None,
            previous_masters: Vec::new(),
            kept: Vec::with_capacity(1),
            masters: Vec::new(),
            taken: Vec::with_capacity(1),
            comment_index,
            tally,
            fresh_layouts: HashSet::new(),
            stood: 0,
        }
    }

    /// The slide [`Slides::one`] was made for as this build keeps it, with the comment elements
    /// and the tally of the whole deck.
    fn only(mut self) -> Option<(Kept, CommentIndex, SlideTally)> {
        Some((self.kept.pop()??, self.comment_index, self.tally))
    }

    /// `listed` as the last build's list when the two are the same, which this build's slides
    /// then compare by pointer; kept for the next build.
    pub(super) fn listed_authors(&mut self, listed: Vec<p188::Author>) -> Arc<ListedAuthors> {
        let shared = match &self.memo.listed_authors {
            Some(last) if last.list == listed => Arc::clone(last),
            _ => Arc::new(ListedAuthors::of(listed)),
        };
        self.memo.listed_authors = Some(Arc::clone(&shared));
        shared
    }

    /// How `kept`'s positions moved to `node`'s: `Some(None)` when they did not, `None` when
    /// the nodes differ in more than positions. A node whose expansion was taken from the last
    /// build at the path `kept` stood at, with no position moved, is the node `kept` was built
    /// from; one taken with its positions moved is walked like any other.
    fn moves(&self, kept: &Node, node: &Node) -> Option<Option<Moves>> {
        if kept.path == node.path && self.memo.expansions.taken(&node.path) {
            Some(None)
        } else {
            Moves::between(kept, node)
        }
    }

    /// The index in the last build of the slide keyed `key`. The keys are read on the first
    /// call of a build, from the slides of the last build no slide has taken yet.
    fn index_of(&mut self, key: &str) -> Option<usize> {
        let (first, previous) = (self.first, &self.previous);
        self.by_key
            .get_or_insert_with(|| {
                previous
                    .iter()
                    .enumerate()
                    .filter_map(|(i, k)| Some((k.as_ref()?.slide.key.clone(), first + i)))
                    .collect()
            })
            .get(key)
            .copied()
    }

    /// The slide the last build kept at `index`, not taken yet.
    fn previous_at(&self, index: usize) -> Option<&Kept> {
        self.previous.get(index - self.first)?.as_ref()
    }

    /// The slide the last build kept at `index`, taken.
    fn take_previous(&mut self, index: usize) -> Option<Kept> {
        self.previous.get_mut(index - self.first)?.take()
    }

    /// Whether the slide `node` at `index` stands where the last build's slide at `index`
    /// stood, written as that slide was: the very node the last build met there (a child
    /// of the root the expansion took whole), or the same key at the same path, where the
    /// expansion took the node from the last build, which it does only for the node the
    /// last build expanded there.
    fn standing(&self, index: usize, node: &Shared) -> bool {
        self.previous_at(index).is_some_and(|kept| {
            Shared::ptr_eq(&kept.node, node)
                || kept.node.key == node.key
                    && kept.node.path == node.path
                    && self.memo.expansions.taken(&node.path)
        })
    }

    /// The index in the last build of the slide `key` names, at `index` in this build: the
    /// same index where the slide kept there has that key, without reading the others.
    fn kept_at(&mut self, index: usize, key: &str) -> Option<usize> {
        if self
            .previous_at(index)
            .is_some_and(|kept| kept.slide.key == key)
        {
            Some(index)
        } else {
            self.index_of(key)
        }
    }

    /// Keeps `components`, those this build expands with.
    pub(super) fn keep_components(&mut self, components: &Arc<DeckComponents>) {
        self.memo.components = Some(Arc::clone(components));
    }

    /// Keeps `asked`, questions the unit rule asked for parts that are no slide.
    pub(super) fn keep_asked(&mut self, asked: Vec<(Source, f64, bool)>) {
        self.memo.asked.extend(asked);
    }

    /// Notes that the slide built next is not kept: the next build takes nothing from it.
    pub(super) fn leave_unkept(&mut self) {
        self.kept.push(None);
        self.taken.push(None);
    }

    /// The slides of this build taken where they stand so far.
    pub(super) fn stood(&self) -> usize {
        self.stood
    }

    /// The slide table of the last build.
    pub(super) fn table(&self) -> Option<Arc<UnitTable>> {
        self.memo.table.clone()
    }

    /// Keeps `table` for the next build to take.
    pub(super) fn keep_table(&mut self, table: Arc<UnitTable>) {
        self.memo.table = Some(table);
    }

    /// The masters' runs of the last build and the parts outside the slides they were held
    /// under.
    pub(super) fn outside(&self) -> Option<&Outside> {
        self.memo.outside.as_ref()
    }

    /// Keeps `outside` for the next build to take.
    pub(super) fn keep_outside(&mut self, outside: Outside) {
        self.memo.outside = Some(outside);
    }

    /// Where this build counts its slides, when an owner follows it.
    pub(super) fn progress(&self) -> Option<&BuildProgress> {
        self.memo.progress.as_deref()
    }

    /// The expansions kept from the last build, with the grandchildren of the root this
    /// build writes as the last build wrote them ([`WrittenMemo::unchanged`]).
    pub(super) fn expansions(&mut self) -> (&mut Expansions, &WrittenMemo) {
        (&mut self.memo.expansions, &self.memo.written)
    }

    /// The corrected pictures the builds computed.
    pub(super) fn bakes(&self) -> Bakes {
        self.memo.bakes.clone()
    }

    /// What the written-tree walks of the last build found.
    pub(super) fn written(&mut self) -> &mut WrittenMemo {
        &mut self.memo.written
    }

    /// What the checks may take for slide `index` of this build, which follows layout
    /// `layout` among this build's `layouts`: the kept checks of a slide taken from the last
    /// build, with whether its layout findings still hold (the deck's layout ids are the last
    /// build's and the slide's layout did not change).
    pub(super) fn checks(
        &self,
        index: usize,
        layout: &str,
        layouts: &[&str],
    ) -> Option<(&Checks, bool)> {
        let kept = self.kept.get(index - self.first)?.as_ref()?;
        self.taken.get(index - self.first).copied().flatten()?;
        let layouts_hold = !self.previous_masters.is_empty()
            && self.masters.len() == self.previous_masters.len()
            && self
                .memo
                .layouts
                .iter()
                .map(String::as_str)
                .eq(layouts.iter().copied())
            && !self.fresh_layouts.contains(layout);
        Some((kept.checks.as_ref()?, layouts_hold))
    }

    /// Keeps what the checks found of slide `index`.
    pub(super) fn keep_checks(&mut self, index: usize, checks: Checks, reused: bool) {
        if let Some(Some(kept)) = self.kept.get_mut(index - self.first) {
            kept.checks = Some(checks);
        }
        self.memo.checked += 1;
        if reused {
            self.memo.checks_reused += 1;
        }
    }

    /// Ends the build: what it kept is what the next one takes from. Returns the comment
    /// elements of its slides: the last build's, less the slides no slide of this build took,
    /// with the changes of the slides it built or moved.
    pub(super) fn finish(mut self) -> (CommentIndex, SlideTally) {
        for kept in self.previous.into_iter().flatten() {
            self.comment_index.remove(&kept.slide.key, &kept.comments);
            self.tally.remove(&kept.slide);
            self.memo.replaced.push(Arc::new(kept));
        }
        self.memo.slides = self.kept;
        self.memo.layouts = self
            .masters
            .iter()
            .flatten()
            .flat_map(|m| m.master.layouts.iter().map(|l| l.key.clone()))
            .collect();
        self.memo.masters = self.masters;
        self.memo.taken = self.taken;
        self.memo.comment_index = self.comment_index.clone();
        self.memo.tally = self.tally;
        (self.comment_index, self.tally)
    }
}

impl Builder<'_> {
    /// The profile the module at `file` is checked with, `None` in a build that runs no lint
    /// rule.
    fn module_profile(&self, file: &str) -> Option<Profile> {
        self.writer.profiles.as_ref().map(|p| p.of(file))
    }

    /// The deck's shared parts so far: those before this builder's own and those it added.
    pub(super) fn counts(&self) -> Counts {
        Counts {
            charts: self.base.charts + self.charts.len(),
            extended_charts: self.base.extended_charts + self.extended_charts.len(),
            diagrams: self.base.diagrams + self.diagrams.len(),
            tags: self.base.tags + tags::parts(&self.writer).map_or(0, |parts| parts.tags.len()),
        }
    }

    fn lengths(&self) -> Lengths {
        Lengths {
            findings: self.writer.findings.len(),
            asked: self.writer.authored_numbers.asked(),
            plans: self.plan.parts.len(),
            show_links: self.show_links.len(),
            counts: self.counts(),
        }
    }

    /// What the build of `node` added since `at`.
    fn output(&mut self, node: &Node, at: &Lengths) -> Output {
        let findings = self.writer.findings[at.findings..].to_vec();
        let (now, base) = (at.counts, self.base);
        Output {
            numbered: !findings.is_empty() || names_a_part(node),
            findings,
            plan: self.plan.parts[at.plans..].to_vec(),
            plan_parts: self.plan_parts[at.plans..].to_vec(),
            sites: self.take_run(),
            from: now,
            charts: self.charts[now.charts - base.charts..].to_vec(),
            extended_charts: self.extended_charts[now.extended_charts - base.extended_charts..]
                .to_vec(),
            diagrams: self.diagrams[now.diagrams - base.diagrams..].to_vec(),
            tags: tags::parts(&self.writer)
                .map(|parts| parts.tags[now.tags - base.tags..].to_vec())
                .unwrap_or_default(),
            show_links: self.show_links[at.show_links..].to_vec(),
        }
    }

    /// What the build of `node` since `at` read besides it, `pinned` when it read a
    /// position.
    fn inputs(&self, node: &Node, at: &Lengths, pinned: bool) -> Inputs {
        let mut files = BTreeSet::new();
        written_in(node, &mut files);
        Inputs {
            profiles: files
                .into_iter()
                .map(|file| (file.to_string(), self.module_profile(file)))
                .collect(),
            numbers: self.writer.authored_numbers.answers_since(at.asked),
            pinned,
            deck: self.deck_reads.clone(),
        }
    }

    /// Whether what a kept part read besides its node reads the same in this build, its
    /// sources taken where `moves` puts them.
    fn same_inputs(&self, inputs: &Inputs, moves: Option<&Moves>) -> bool {
        if moves.is_some() && inputs.pinned {
            return false;
        }
        let DeckReads {
            slide_size,
            language,
        } = &inputs.deck;
        if slide_size.is_some_and(|size| size != self.slide_size)
            || language.as_ref().is_some_and(|l| l.0 != self.language)
        {
            return false;
        }
        if moves.is_none() && self.settled {
            return true;
        }
        inputs
            .profiles
            .iter()
            .all(|(file, profile)| self.module_profile(file) == *profile)
            && inputs.numbers.iter().all(|(source, n, answer)| {
                let source = match moves {
                    Some(m) => match m.moved(source) {
                        Some(s) => Cow::Owned(s),
                        None => return false,
                    },
                    None => Cow::Borrowed(source),
                };
                self.writer.authored_numbers.answer(&source, *n) == *answer
            })
    }

    /// A master, from the last build where its inputs are unchanged, built otherwise, with
    /// where its shape-tree elements and its layouts' were written.
    pub(super) fn master_memoized(
        &mut self,
        node: &Node,
        index: usize,
        slides: &mut Slides<'_>,
    ) -> (Master, Arc<[ShapeSite]>) {
        let at = self.lengths();
        let before: Vec<String> = self.layouts.keys().cloned().collect();
        let mut previous = slides
            .previous_masters
            .get_mut(index)
            .and_then(Option::take);
        if let Some(kept) = previous.take_if(|kept| {
            kept.before == before
                && kept.out.from == at.counts
                && slides.moves(&kept.node, node).is_some_and(|moves| {
                    self.same_inputs(&kept.inputs, moves.as_ref())
                        && (moves.is_none() || kept.moved(&moves, node))
                })
        }) {
            self.replay(&kept.out);
            self.layouts.extend(kept.layouts.iter().cloned());
            if let Some((id, theme)) = &kept.theme {
                self.sites.themes.insert(id.clone(), theme.clone());
            }
            // Where the master and its layouts are written now: the node it is kept for may
            // stand elsewhere than the one it was built from.
            self.record_roots(node, &kept.master);
            let master = kept.master.clone();
            let run = Arc::clone(&kept.out.sites);
            slides.masters.push(Some(kept));
            slides.memo.masters_reused += 1;
            return (master, run);
        }
        self.positions_read = false;
        self.deck_reads = DeckReads::default();
        let master = self.master(node, index);
        self.record_roots(node, &master);
        slides.memo.masters_built += 1;
        slides.fresh_layouts.extend(fresh_layouts(
            previous.as_ref().map(|kept| &kept.master),
            &master,
        ));
        let kept = self.kept_master(node, &master, &at, before);
        let run = Arc::clone(&kept.out.sites);
        slides.masters.push(Some(kept));
        (master, run)
    }

    /// What is kept of `master`, which `node` was just built to, from where `at` measured the
    /// deck's shared records, `before` being the layout ids defined before it.
    fn kept_master(
        &mut self,
        node: &Node,
        master: &Master,
        at: &Lengths,
        before: Vec<String>,
    ) -> KeptMaster {
        let out = self.output(node, at);
        let inputs = self.inputs(node, at, self.positions_read);
        let layouts = master
            .layouts
            .iter()
            .filter_map(|l| Some((l.key.clone(), self.layouts.get(&l.key)?.clone())))
            .collect();
        KeptMaster {
            node: node.clone(),
            inputs,
            before,
            master: master.clone(),
            layouts,
            theme: self
                .sites
                .themes
                .get_key_value(&PartId::new(MASTER, &master.key))
                .map(|(id, site)| (id.clone(), site.clone())),
            out,
        }
    }

    /// A slide built as `node` writes it and kept for no later build.
    pub(super) fn slide_made(&mut self, node: &Node, index: usize) -> MadeSlide {
        let (slide, comments) = self.slide(node, index);
        MadeSlide {
            slide: Slide::shared(slide),
            site: Arc::new(Site::from(node)),
            comments,
            run: self.take_run(),
        }
    }

    /// A slide, from the last build where its inputs are unchanged, built otherwise.
    pub(super) fn slide_memoized(
        &mut self,
        shared: &Shared,
        index: usize,
        slides: &mut Slides<'_>,
    ) -> MadeSlide {
        let node: &Node = shared;
        let at = self.lengths();
        let now = at.counts;
        slides.memo.slides_visited += 1;
        let layout = match node.props.get("layout") {
            Some(Prop::String(layout)) => self.layouts.get(layout),
            _ => None,
        };
        // A slide standing where it stood, written as it was, is taken on what the build
        // knows of the whole deck: what its layout gives, where its parts start and whether the
        // inputs every kept part read are settled.
        if slides.standing(index, shared)
            && let Some(kept) = slides.previous_at(index)
            && kept.layout.as_ref() == layout
            && (kept.out.from == now || !kept.out.numbered)
            && self.same_inputs(&kept.inputs, None)
            && let Some(mut kept) = slides.take_previous(index)
        {
            let slide = self.take_kept(&mut kept, now, index, index);
            let made = kept.made(slide);
            slides.kept.push(Some(kept));
            slides.taken.push(Some(index));
            slides.memo.reused += 1;
            slides.stood += 1;
            return made;
        }
        slides.memo.compared += 1;
        let layout = layout.cloned();
        let key = match &node.key {
            Some(k) => Cow::Borrowed(k.as_str()),
            None => Cow::Owned(format!("slide{}", index + 1)),
        };
        let from = slides.kept_at(index, key.as_ref());
        if let Some(from) = from
            && let Some(mut kept) = slides.take_previous(from)
        {
            let before = Arc::clone(&kept.comments);
            if kept.layout == layout
                && kept
                    .listed_authors
                    .as_ref()
                    .is_none_or(|a| Arc::ptr_eq(a, &self.imported_authors))
                && (kept.out.from == now || !kept.out.numbered)
                && let Some(moves) = slides.moves(&kept.node, node)
                && self.same_inputs(&kept.inputs, moves.as_ref())
                && (moves.is_none() || kept.moved(&moves, shared))
            {
                let slide = self.take_kept(&mut kept, now, index, from);
                if moves.is_some() {
                    slides.memo.moved += 1;
                    kept.site = Arc::new(Site::from(node));
                }
                // Moved positions move the sources the slide's comments count under.
                if *before != *kept.comments {
                    slides.comment_index.remove(&kept.slide.key, &before);
                    slides.comment_index.add(&kept.slide.key, &kept.comments);
                }
                let made = kept.made(slide);
                slides.kept.push(Some(kept));
                slides.taken.push(Some(from));
                slides.memo.reused += 1;
                return made;
            }
            // Built again below, which counts what the slide yields now.
            slides.comment_index.remove(&kept.slide.key, &before);
            slides.tally.remove(&kept.slide);
            slides.memo.replaced.push(Arc::new(kept));
        }
        let (authors, legacy) = (self.author_calls.len(), self.legacy_calls.len());
        self.positions_read = false;
        self.deck_reads = DeckReads::default();
        let (slide, comments) = self.slide(node, index);
        slides.memo.authors_resolved += (self.author_calls.len() - authors) as u64;
        let slide = Slide::shared(slide);
        slides.comment_index.add(&slide.key, &comments);
        slides.tally.add(&slide);
        slides.memo.built += 1;
        slides.taken.push(None);
        let out = self.output(node, &at);
        let inputs = self.inputs(node, &at, self.positions_read);
        let kept = Kept {
            site: Arc::new(Site::from(node)),
            node: shared.clone(),
            layout,
            inputs,
            slide: Arc::clone(&slide),
            out,
            authors: Arc::from(&self.author_calls[authors..]),
            listed_authors: (self.author_calls.len() > authors)
                .then(|| Arc::clone(&self.imported_authors)),
            legacy: self.legacy_calls[legacy..].to_vec(),
            comments,
            checks: None,
        };
        let made = kept.made(slide);
        slides.kept.push(Some(kept));
        made
    }

    /// Adds what a kept part's build added to the records the deck's parts share.
    fn replay(&mut self, out: &Output) {
        self.writer.findings.extend(out.findings.iter().cloned());
        self.plan.parts.extend(out.plan.iter().cloned());
        self.plan_parts.extend(out.plan_parts.iter().copied());
        self.charts.extend(out.charts.iter().cloned());
        self.extended_charts
            .extend(out.extended_charts.iter().cloned());
        self.diagrams.extend(out.diagrams.iter().cloned());
        self.show_links.extend(out.show_links.iter().cloned());
        if let Some(parts) = tags::parts_mut(&mut self.writer) {
            parts.tags.extend(out.tags.iter().cloned());
        }
    }

    /// The kept slide, which stood at `from` in the last build, as this build makes it at
    /// `index`: its plan on that index and its plan and sites on its key, its parts added after
    /// `now`, its references to them renumbered, its comment authors asked for again.
    fn take_kept(&mut self, kept: &mut Kept, now: Counts, index: usize, from: usize) -> Arc<Slide> {
        let part = PartRef::Slide(index);
        // The plan of a kept slide stands on the index it was kept at, its plan and sites on its
        // key;
        // a slide written with no key is keyed by its index, so a move can key it again. The
        // sites of one slide share one unit, so the first tells them all.
        if from != index {
            kept.out.plan_parts.fill(part);
            for plan in &mut kept.out.plan {
                if !plan.of(SLIDE, &kept.slide.key) {
                    Arc::make_mut(plan).part = PartId::new(SLIDE, &kept.slide.key);
                }
            }
            if let Some(site) = kept.out.sites.first()
                && !site.of(SLIDE, &kept.slide.key)
            {
                let id = PartId::new(SLIDE, &kept.slide.key);
                kept.out.sites = kept
                    .out
                    .sites
                    .iter()
                    .map(|site| ShapeSite {
                        part: id.clone(),
                        ..site.clone()
                    })
                    .collect();
            }
        }
        self.replay(&kept.out);
        // The kept slide is taken as it is; a renumbered reference or comment author is
        // written on a copy of it, which the slide keeps for the next build. Only a kind of
        // part the slide added moves with it, so a slide that added none of a kind whose
        // count moved renumbers nothing.
        let mut slide = Arc::clone(&kept.slide);
        let from = kept.out.from;
        let shifted = |before: usize, after: usize, added: usize| added > 0 && before != after;
        if shifted(from.charts, now.charts, kept.out.charts.len())
            || shifted(
                from.extended_charts,
                now.extended_charts,
                kept.out.extended_charts.len(),
            )
            || shifted(from.diagrams, now.diagrams, kept.out.diagrams.len())
            || shifted(from.tags, now.tags, kept.out.tags.len())
        {
            let moved = |at: usize, from: usize, to: usize, added: usize| {
                if (from..from + added).contains(&at) {
                    at - from + to
                } else {
                    at
                }
            };
            let renumber = |rels: &mut Vec<Relationship>| {
                for rel in rels {
                    rel.target = match rel.target {
                        RelTarget::Chart(i) => RelTarget::Chart(moved(
                            i,
                            from.charts,
                            now.charts,
                            kept.out.charts.len(),
                        )),
                        RelTarget::ExtendedChart(i) => RelTarget::ExtendedChart(moved(
                            i,
                            from.extended_charts,
                            now.extended_charts,
                            kept.out.extended_charts.len(),
                        )),
                        RelTarget::Diagram(i) => RelTarget::Diagram(moved(
                            i,
                            from.diagrams,
                            now.diagrams,
                            kept.out.diagrams.len(),
                        )),
                        RelTarget::Product(ProductTarget::Part(i)) => RelTarget::Product(
                            ProductTarget::Part(moved(i, from.tags, now.tags, kept.out.tags.len())),
                        ),
                        RelTarget::Asset(_)
                        | RelTarget::External(_)
                        | RelTarget::Internal(_)
                        | RelTarget::Workbook
                        | RelTarget::Product(ProductTarget::Unit(_)) => continue,
                    };
                }
            };
            let slide = Arc::make_mut(&mut slide);
            renumber(&mut slide.rels);
            if let Some(notes) = &mut slide.notes {
                renumber(&mut notes.rels);
            }
        }
        // The listed authors stand as they were, so each ask resolves as it did.
        for call in kept.authors.iter() {
            self.list_author(call);
        }
        for (at, author, initials) in &kept.legacy {
            let (author_id, idx) = self.legacy_author(author, initials);
            let same = slide
                .legacy_comments
                .get(*at)
                .is_none_or(|c| c.author_id == author_id && c.idx == Some(idx));
            if !same && let Some(comment) = Arc::make_mut(&mut slide).legacy_comments.get_mut(*at) {
                comment.author_id = author_id;
                comment.idx = Some(idx);
            }
        }
        // The slide as taken now counts its parts from where they start in this build.
        kept.out.from = now;
        if !Arc::ptr_eq(&slide, &kept.slide) {
            kept.slide = Arc::clone(&slide);
        }
        slide
    }
}

impl Output {
    /// The records placed where `moves` puts their elements.
    fn moved(&self, moves: &Moves) -> Option<Output> {
        Some(Output {
            findings: self
                .findings
                .iter()
                .map(|d| moves.diagnostic(d))
                .collect::<Option<_>>()?,
            plan: self
                .plan
                .iter()
                .map(|p| moves.plan(p).map(Arc::new))
                .collect::<Option<_>>()?,
            sites: self
                .sites
                .iter()
                .map(|s| moves.shape_site(s))
                .collect::<Option<_>>()?,
            show_links: self
                .show_links
                .iter()
                .map(|link| link.moved(moves))
                .collect::<Option<_>>()?,
            ..self.clone()
        })
    }
}

impl Inputs {
    /// The inputs with their sources where `moves` puts them.
    fn moved(&self, moves: &Moves) -> Option<Inputs> {
        Some(Inputs {
            numbers: self
                .numbers
                .iter()
                .map(|(s, n, answer)| Some((moves.moved(s)?, *n, *answer)))
                .collect::<Option<_>>()?,
            ..self.clone()
        })
    }
}

impl Kept {
    /// The slide as a build has it, `slide` being what the build made of it.
    fn made(&self, slide: Arc<Slide>) -> MadeSlide {
        MadeSlide {
            slide,
            site: Arc::clone(&self.site),
            comments: Arc::clone(&self.comments),
            run: Arc::clone(&self.out.sites),
        }
    }

    /// Moves what the slide kept to where `moves` puts its elements, and takes `node` as
    /// what it was built from; `false`, changing nothing, when a record has no move.
    fn moved(&mut self, moves: &Option<Moves>, node: &Shared) -> bool {
        let Some(moves) = moves else { return true };
        let (Some(out), Some(inputs)) = (self.out.moved(moves), self.inputs.moved(moves)) else {
            return false;
        };
        let checks = match &self.checks {
            Some(c) => match c.moved(moves) {
                Some(c) => Some(c),
                None => return false,
            },
            None => None,
        };
        let comments = match self
            .comments
            .iter()
            .map(|site| match site {
                Some(site) => moves.site(site).map(Some),
                None => Some(None),
            })
            .collect::<Option<CommentSites>>()
        {
            Some(comments) => comments,
            None => return false,
        };
        self.out = out;
        self.inputs = inputs;
        self.checks = checks;
        self.comments = comments;
        self.node = node.clone();
        true
    }
}

impl KeptMaster {
    /// [`Kept::moved`] for a master.
    fn moved(&mut self, moves: &Option<Moves>, node: &Node) -> bool {
        let Some(moves) = moves else { return true };
        let (Some(out), Some(inputs)) = (self.out.moved(moves), self.inputs.moved(moves)) else {
            return false;
        };
        let theme = match &self.theme {
            Some((id, t)) => match moves.site(t) {
                Some(t) => Some((id.clone(), t)),
                None => return false,
            },
            None => None,
        };
        self.out = out;
        self.inputs = inputs;
        self.theme = theme;
        self.node = node.clone();
        true
    }
}

/// The layouts of `master`, built again, whose checks of a slide do not hold from the last
/// build: those whose content differs from the last build's master at its place, or which that
/// master did not have; every one when the last build had no master there. A slide's layout
/// findings read its layout's placeholders and the deck's layout ids alone (a slide's
/// placeholder pairs with its layout's, `Scope::unpaired_placeholders`), so the master's own
/// part, theme and relationships do not reach them.
fn fresh_layouts<'m>(
    previous: Option<&'m Master>,
    master: &'m Master,
) -> impl Iterator<Item = String> + 'm {
    let previous_layouts = previous.map(|p| p.layouts.as_slice()).unwrap_or_default();
    master
        .layouts
        .iter()
        .filter(move |layout| !previous_layouts.contains(layout))
        .map(|layout| layout.key.clone())
}

/// The modules `node` and the nodes under it were written in.
fn written_in<'n>(node: &'n Node, files: &mut BTreeSet<&'n str>) {
    if let Some(source) = &node.source {
        files.insert(&source.file);
    }
    for child in &node.children {
        if let Child::Node(n) = child {
            written_in(n, files);
        }
    }
}

/// Whether `node` or a node under it names a chart, an extended chart or a diagram part by
/// its number (`chart:2`), which renumbering would not follow.
fn names_a_part(node: &Node) -> bool {
    fn prop(p: &Prop) -> bool {
        match p {
            Prop::String(s) => ["chart:", "chartex:", "diagram:"]
                .iter()
                .any(|prefix| s.trim().starts_with(prefix)),
            Prop::List(items) => items.iter().any(prop),
            Prop::Object(o) => o.values().any(prop),
            _ => false,
        }
    }
    node.props.values().any(prop)
        || node.children.iter().any(|c| match c {
            Child::Node(n) => names_a_part(n),
            Child::Text(_) => false,
        })
}
