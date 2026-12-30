//! A build of a deck that follows an edit: the last build's deck with the slides and the masters
//! the edit wrote built again ([`patch_deck_stepping`]).
//!
//! A build of the whole tree meets every slide at each of its stages, if only to tell that it
//! stands as it stood. The evaluation tells which children of the root it put anew, so a build
//! that follows an edit walks, expands, builds and checks the slides and the masters under those
//! alone, and has the last build's deck, plans, sites and findings for the others.
//!
//! What it gives is what a build of the whole tree gives. It gives up, and the whole tree is
//! built, where an edit reaches past the slides it wrote or their place in a list cannot be
//! told:
//!
//! - a child of the root is added, removed or moved, or one that is no slide, no section and no
//!   master is written otherwise; a section holds other slides than it held;
//! - a master changed its theme, a slide layout it holds or a file it names, or it is one a plan
//!   lays out or that adds a chart, a diagram or a tag list ([`KeptMaster::stands_for`]);
//! - a component's or a kit's file changed, or a file a part of the deck holds;
//! - a slide changed what the deck structure tells the others (its visibility, its footnotes, a
//!   title an element shows), how many charts, diagrams or tag lists it adds to the deck's,
//!   which files and slides it names, whom its comments are by or whether it has notes;
//! - a number an element states is one a part the edit did not write asked for, where another
//!   element stands at the same source ([`SlideMemo::asked_beside`]);
//! - it finds something where the last build found nothing, for a finding stands among the
//!   others' in the order of the tree, or it finds an error.
//!
//! The memo stands as the last build left it until the build's owner takes the patch
//! ([`SlideMemo::keep_patch`]), but for the expansions of the slides expanded again, which leave
//! it: a build after a patch given up expands those slides afresh.
//!
//! Bound: [`MOST`] children of the root; an edit of more is built whole.

use super::*;
use crate::anew::{ChildAnew, Swap};
use crate::deck::checks::Checked;
use crate::deck::index::put_run;
use crate::deck_components::is_component_file;
use crate::library::Reexpanded;
use crate::lint::Rewalked;
use crate::structure::Rewritten;
use typecore_registry::authored::{AuthoredNumbers, NumberEdit};
use typecore_registry::sites::listed_at;
use typecore_registry::steps::yield_now;

/// The most children of the root written otherwise that a build follows.
const MOST: usize = 16;

/// The last build of a deck, as its owner holds it.
pub struct LastBuild<'b> {
    /// The deck, laid out.
    pub deck: &'b Deck,
    pub layout: &'b LayoutPlan,
    pub sites: &'b Sites,
    pub comments: &'b Arc<[CommentSites]>,
}

/// A deck as the last build made it, with the slides an edit wrote built again.
pub struct DeckPatch {
    /// The slides built again or moved, by position, in order.
    pub slides: Vec<usize>,
    /// The masters that hold otherwise than in the last build's deck, by position, in order.
    pub masters: Vec<usize>,
    /// The deck: those of `slides` stand as they were built, before they are laid out, and
    /// every other part as the last build laid it out.
    pub deck: Deck,
    pub layout: LayoutPlan,
    pub sites: Sites,
    pub comments: Arc<[CommentSites]>,
    pub comment_index: CommentIndex,
    pub tally: SlideTally,
    /// The runs of the last build's findings this build has otherwise.
    pub findings: Vec<Swap<Diagnostic>>,
    /// What the memo keeps of it ([`SlideMemo::keep_patch`]).
    pub kept: PatchKept,
}

/// What a build that followed an edit made of the slides it built, for the memo to keep once the
/// build's owner takes it.
pub struct PatchKept {
    children: Vec<(ChildAnew, Rewalked)>,
    numbers: Arc<NumberEdit>,
    expanded: Vec<Reexpanded>,
    rewritten: Vec<Rewritten>,
    slides: Vec<(usize, Kept)>,
    masters: Vec<(usize, KeptMaster)>,
    table: Arc<UnitTable>,
    comment_index: CommentIndex,
    tally: SlideTally,
    /// The work the slides' builds counted.
    work: SlideMemo,
    /// The slides looked at: those built again and those beside them whose morphs pair anew.
    visited: BTreeSet<usize>,
}

impl PatchKept {
    /// The children of the root written otherwise than the last build met them, in order.
    pub fn children(&self) -> impl Iterator<Item = &ChildAnew> {
        self.children.iter().map(|(child, _)| child)
    }
}

/// The last build of the deck `root` evaluated to, `last`, with the slides built again that
/// stand otherwise under `anew`, the children of the root that are not the very nodes the last
/// build met: `None` where a build of the whole tree is needed (the module's text tells where).
/// `memo` is what the last build kept and `edited` the modules written since. Every other child
/// of the root, the root's own props and every other file stand as they stood.
///
/// Run in steps (`typecore_registry::steps`): it yields after each slide it walks, expands or
/// builds.
#[allow(clippy::too_many_arguments)]
pub async fn patch_deck_stepping(
    registry: &Registry,
    root: &Node,
    anew: &[usize],
    edited: &BTreeSet<String>,
    profiles: &Profiles,
    memo: &mut SlideMemo,
    last: &LastBuild<'_>,
) -> Option<DeckPatch> {
    let count = root.children.len();
    let components = Arc::clone(memo.components.as_ref()?);
    let components = (!components.is_empty()).then_some(&*components);
    let held = |path: &String| is_component_file(path) || last.deck.assets.contains_key(path);
    if anew.len() > MOST
        || memo.slides.len() != last.deck.slides.len()
        || edited.iter().any(held)
        || !memo.written.follows(count, profiles)
        || !memo.expansions.follows(count, components)
    {
        return None;
    }
    let mut children = Vec::with_capacity(anew.len());
    for &at in anew {
        let Child::Node(now) = root.children.get(at)? else {
            return None;
        };
        let child = ChildAnew::of(at, memo.written.walked_child(at)?, now)?;
        let walked = memo.written.rewalked(registry, &child, profiles).await?;
        children.push((child, walked));
    }
    let mut sites = last.sites.clone();
    for (was, is) in children.iter().flat_map(|(_, walked)| walked.calls()) {
        if !sites.library_calls.replace_run(was, is) {
            return None;
        }
    }
    // The library's notices stand at the first call of a contract in the whole deck.
    let pins = memo.expansions.pins()?;
    for (was, is) in children.iter().flat_map(|(_, walked)| walked.uses()) {
        if registry.update_notices_of(&**was, pins) != registry.update_notices_of(&**is, pins) {
            return None;
        }
    }
    let (expanded, rewritten) = memo
        .expanded_again(registry, root, &children, components)
        .await?;
    let numbers = Arc::new(memo.written.renumbered(&children));
    let slides = memo.slides_under(&children, &expanded)?;
    let rebuilt = memo.masters_among(&children, &expanded)?;
    let answers: Vec<(Source, f64)> = numbers
        .answered_anew(memo.written.index())
        .map(|(source, n)| (source.clone(), n))
        .collect();
    if memo.asked_beside(&answers, &slides, &rebuilt) {
        return None;
    }
    if let Some(progress) = &memo.progress {
        progress.start_parts(last.deck.slides.len());
        progress.parts_taken(last.deck.slides.len() - slides.len());
    }
    let mut deck = last.deck.clone();
    let mut masters = Vec::new();
    let mut masters_made = Vec::with_capacity(rebuilt.len());
    let shows = Shows::of(&last.deck.presentation, profiles);
    let mut findings: Vec<Swap<Diagnostic>> = Vec::new();
    for (at, node) in rebuilt {
        let held = memo.masters.get(at)?.as_ref()?;
        let mut builder = memo.builder(registry, root, profiles, &numbers, held.out.from);
        let before = memo.masters[..at].iter().flatten();
        let layouts = before.flat_map(|m| m.layouts.iter().cloned());
        builder.layouts.extend(layouts);
        let measured = builder.lengths();
        let master = builder.master(&node, at);
        builder.record_roots(&node, &master);
        let now = builder.kept_master(&node, &master, &measured, held.before.clone());
        if !now.stands_for(held) {
            return None;
        }
        put_run(&mut sites.parts.outside, &held.out.sites, &now.out.sites);
        sites.roots.append(&mut builder.sites.roots);
        sites.themes.extend(now.theme.clone());
        findings.push(Swap {
            was: held.out.findings.clone(),
            is: now.out.findings.clone(),
        });
        findings.push(Swap {
            was: shows.lost(&held.out.show_links),
            is: shows.lost(&now.out.show_links),
        });
        if now.master != held.master {
            put(&mut deck.masters, at, std::slice::from_ref(&now.master))?;
            masters.push(at);
        }
        masters_made.push((at, now));
        yield_now().await;
    }
    let mut layout = last.layout.clone();
    let mut comments: Option<Vec<CommentSites>> = None;
    let mut comment_index = memo.comment_index.clone();
    let mut tally = memo.tally;
    let mut work = SlideMemo::default();
    let mut made: Vec<(usize, Kept)> = Vec::with_capacity(slides.len());
    for (at, node) in &slides {
        let at = *at;
        let held = memo.slides.get(at)?.as_ref()?;
        let mut builder = memo.builder(registry, root, profiles, &numbers, held.out.from);
        if let Some(Prop::String(layout)) = node.props.get("layout") {
            let mut layouts = memo.masters.iter().flatten().flat_map(|m| &m.layouts);
            let gives = layouts.find(|(key, _)| key == layout);
            builder.layouts.extend(gives.cloned());
        }
        let mut one = Slides::one(&mut work, at, held.clone(), comment_index, tally);
        builder.slide_memoized(node, at, &mut one);
        let mut now;
        (now, comment_index, tally) = one.only()?;
        now.number_comments_as(held);
        if !now.stands_for(held) {
            return None;
        }
        put(&mut deck.charts, now.out.from.charts, &now.out.charts)?;
        put(
            &mut deck.extended_charts,
            now.out.from.extended_charts,
            &now.out.extended_charts,
        )?;
        put(&mut deck.diagrams, now.out.from.diagrams, &now.out.diagrams)?;
        put(&mut deck.tags, now.out.from.tags, &now.out.tags)?;
        put(&mut deck.slides, at, std::slice::from_ref(&now.slide))?;
        if let [plan] = &now.out.plan[..] {
            let place = layout.place(&sites.parts.table.order, SLIDE, &now.slide.key)?;
            layout.parts[place] = Arc::clone(plan);
        }
        put(&mut sites.units, at, std::slice::from_ref(&now.site))?;
        put(
            &mut sites.parts.units,
            at,
            std::slice::from_ref(&now.out.sites),
        )?;
        let listed = listed_at(&now.site);
        if sites.listed_source(at) != listed {
            Arc::make_mut(&mut sites.parts.table).relist(at, listed.cloned());
        }
        if now.comments != held.comments {
            let comments = comments.get_or_insert_with(|| last.comments.to_vec());
            put(comments, at, std::slice::from_ref(&now.comments))?;
        }
        if let Some(progress) = &memo.progress {
            progress.part_built();
        }
        made.push((at, now));
        yield_now().await;
    }
    for ((_, walked), again) in children.iter().zip(&expanded) {
        findings.extend(walked.units.iter().cloned());
        findings.extend(walked.convenience.iter().cloned());
        findings.extend(again.checks.iter().cloned());
        findings.extend(again.findings.iter().cloned());
    }
    let mut visited = memo.checked_again(&deck, &shows, &slides, &mut made, &mut findings)?;
    visited.extend(slides.iter().map(|(at, _)| *at));
    findings.retain(|swap| !swap.settled());
    if findings
        .iter()
        .any(|swap| swap.was.is_empty() || swap.is.iter().any(Diagnostic::is_error))
    {
        return None;
    }
    Some(DeckPatch {
        slides: made.iter().map(|(at, _)| *at).collect(),
        masters,
        deck,
        layout,
        comments: comments.map_or_else(|| Arc::clone(last.comments), Arc::from),
        comment_index: comment_index.clone(),
        tally,
        findings,
        kept: PatchKept {
            children,
            numbers,
            expanded,
            rewritten,
            slides: made,
            masters: masters_made,
            table: Arc::clone(&sites.parts.table),
            comment_index,
            tally,
            work,
            visited,
        },
        sites,
    })
}

/// Puts `parts` in place of those `all` holds from `from` on; `None`, with nothing put, where it
/// does not hold as many.
fn put<T: Clone>(all: &mut [T], from: usize, parts: &[T]) -> Option<()> {
    all.get_mut(from..from + parts.len())?
        .clone_from_slice(parts);
    Some(())
}

impl SlideMemo {
    /// The children of `root` in `children` expanded again, with the slides that stand otherwise
    /// under them; `None` where one of these changed what the deck structure tells another
    /// element, or an expansion cannot go on from what is kept.
    async fn expanded_again(
        &mut self,
        registry: &Registry,
        root: &Node,
        children: &[(ChildAnew, Rewalked)],
        components: Option<&DeckComponents>,
    ) -> Option<(Vec<Reexpanded>, Vec<Rewritten>)> {
        let mut rewritten = Vec::new();
        for (child, _) in children {
            rewritten.extend(self.expansions.rewritten(registry, child)?);
        }
        let mut retitled = HashSet::new();
        for slide in &rewritten {
            if self.expansions.retitled(slide)? {
                retitled.insert(self.expansions.slide_key(slide.index)?.to_string());
            }
        }
        let mut expanded = Vec::with_capacity(children.len());
        for (child, _) in children {
            let again = self
                .expansions
                .reexpanded(registry, root, child, components)
                .await?;
            expanded.push(again);
        }
        (!self.expansions.read_titles_of(&retitled, &expanded)).then_some((expanded, rewritten))
    }

    /// The slides written otherwise under `children`, by position, each as `expanded` has it.
    fn slides_under(
        &self,
        children: &[(ChildAnew, Rewalked)],
        expanded: &[Reexpanded],
    ) -> Option<Vec<(usize, Shared)>> {
        let mut slides = Vec::new();
        for ((child, _), again) in children.iter().zip(expanded) {
            if child.master() {
                continue;
            }
            if !child.section() {
                slides.push((self.expansions.slide_at(child.at, 0)?, again.inner.clone()));
                continue;
            }
            for &(place, _) in &child.changed {
                let Child::Node(slide) = again.inner.children.get(place)? else {
                    return None;
                };
                slides.push((self.expansions.slide_at(child.at, place)?, slide.clone()));
            }
        }
        Some(slides)
    }

    /// The masters among `children`, by position, each as `expanded` has it.
    fn masters_among(
        &self,
        children: &[(ChildAnew, Rewalked)],
        expanded: &[Reexpanded],
    ) -> Option<Vec<(usize, Shared)>> {
        let among = children.iter().zip(expanded);
        among
            .filter(|((child, _), _)| child.master())
            .map(|((child, _), again)| {
                let at = self
                    .masters
                    .iter()
                    .position(|m| m.as_ref().is_some_and(|m| m.node.path == child.now.path))?;
                Some((at, again.inner.clone()))
            })
            .collect()
    }

    /// Whether a part the last build made, other than the slides at `written` and the masters at
    /// `rebuilt`, asked the unit rule for one of `numbers`, each at its source.
    fn asked_beside(
        &mut self,
        numbers: &[(Source, f64)],
        written: &[(usize, Shared)],
        rebuilt: &[(usize, Shared)],
    ) -> bool {
        if numbers.is_empty() {
            return false;
        }
        let among = |asked: &[(Source, f64, bool)], source: &Source, n: f64| {
            asked
                .iter()
                .any(|(at, asked, _)| at == source && asked.to_bits() == n.to_bits())
        };
        let asking = self.asking.get_or_insert_with(|| {
            let mut asking: HashMap<Source, BTreeSet<usize>> = HashMap::new();
            for (at, kept) in self.slides.iter().enumerate() {
                for (source, ..) in kept.iter().flat_map(|kept| &kept.inputs.numbers) {
                    match asking.get_mut(source) {
                        Some(slides) => slides.insert(at),
                        None => asking.entry(source.clone()).or_default().insert(at),
                    };
                }
            }
            asking
        });
        numbers.iter().any(|(source, n)| {
            let slides = asking.get(source).into_iter().flatten().filter(|at| {
                let kept = self.slides.get(**at).and_then(Option::as_ref);
                !written.iter().any(|(i, _)| i == *at)
                    && kept.is_some_and(|kept| among(&kept.inputs.numbers, source, *n))
            });
            let masters = self.masters.iter().enumerate();
            let masters = masters.filter(|(at, _)| !rebuilt.iter().any(|(i, _)| i == at));
            among(&self.asked, source, *n)
                || masters
                    .filter_map(|(_, m)| Some(&m.as_ref()?.inputs.numbers))
                    .any(|asked| among(asked, source, *n))
                || slides.count() > 0
        })
    }

    /// A builder that builds one part as the build of the whole tree of `root` would, `numbers`
    /// being what the edit wrote: after the parts counted in `from`, those the parts before it
    /// added, and for the authors the deck lists. It knows no slide layout.
    fn builder<'r>(
        &self,
        registry: &'r Registry,
        root: &Node,
        profiles: &Profiles,
        numbers: &Arc<NumberEdit>,
        from: Counts,
    ) -> Builder<'r> {
        let mut writer = Writer::new(registry, registry);
        writer.profiles = Some(profiles.clone());
        writer.preserved = Arc::clone(&self.preserved);
        writer.authored_numbers =
            AuthoredNumbers::edited(Arc::clone(self.written.index()), Arc::clone(numbers));
        let language = builds::text_language(root).map(str::to_owned);
        let mut builder = Builder::new(registry, writer, slide_size(root), language);
        builder.base = from;
        if let Some(parts) = tags::parts_mut(&mut builder.writer) {
            parts.before = from.tags;
        }
        if let Some(authors) = &self.listed_authors {
            builder.imported_authors = Arc::clone(authors);
        }
        builder
    }

    /// Checks `made`, the slides of `deck` built again from `slides`, and adds what the builds
    /// and the checks find of them and of the slides beside them otherwise to `findings`.
    /// Answers the slides whose morphs it paired again.
    fn checked_again(
        &self,
        deck: &Deck,
        shows: &Shows<'_>,
        slides: &[(usize, Shared)],
        made: &mut [(usize, Kept)],
        findings: &mut Vec<Swap<Diagnostic>>,
    ) -> Option<BTreeSet<usize>> {
        let checked = Checked::of(deck);
        let mut paired = BTreeSet::new();
        for ((at, now), (_, node)) in made.iter_mut().zip(slides) {
            let at = *at;
            let held = self.slides.get(at)?.as_ref()?;
            let before = held.checks.as_ref()?;
            let checks = match now.checks.take() {
                Some(checks) => checks,
                None => checked.slide(at, node),
            };
            findings.push(Swap {
                was: held.out.findings.clone(),
                is: now.out.findings.clone(),
            });
            findings.push(Swap {
                was: shows.lost(&held.out.show_links),
                is: shows.lost(&now.out.show_links),
            });
            findings.push(Swap {
                was: before.layout().to_vec(),
                is: checks.layout().to_vec(),
            });
            if !checks.pairs_as(before) {
                paired.extend(at.checked_sub(1));
                paired.extend((at..=at + 1).take_while(|at| *at < deck.slides.len()));
            }
            now.checks = Some(checks);
        }
        let was = |at: usize| self.slides.get(at)?.as_ref()?.checks.as_ref();
        let is = |at: usize| match made.iter().find(|(i, _)| *i == at) {
            Some((_, now)) => now.checks.as_ref(),
            None => was(at),
        };
        for &at in &paired {
            let before = at.checked_sub(1);
            findings.push(Swap {
                was: checked.morph_findings(at, was(at)?, before.and_then(was), was(at + 1)),
                is: checked.morph_findings(at, is(at)?, before.and_then(is), is(at + 1)),
            });
        }
        Some(paired)
    }

    /// Makes `patch`, a build of `root` that followed an edit ([`patch_deck_stepping`]) and its
    /// owner took, the last build: what is kept is what a build of the whole tree would keep.
    pub fn keep_patch(&mut self, root: &Node, patch: PatchKept) {
        let PatchKept {
            children,
            numbers,
            expanded,
            rewritten,
            slides,
            masters,
            table,
            comment_index,
            tally,
            work,
            visited,
        } = patch;
        let (children, walked): (Vec<_>, Vec<_>) = children.into_iter().unzip();
        let count = self.slides.len() as u64;
        // Every other slide stands, its checks with it.
        let stood = count - slides.len() as u64;
        self.reused += stood + work.reused;
        self.checked += count;
        self.checks_reused += stood + work.reused;
        self.masters_built += masters.len() as u64;
        self.masters_reused += (self.masters.len() - masters.len()) as u64;
        self.built += work.built;
        self.compared += work.compared;
        self.moved += work.moved;
        self.authors_resolved += work.authors_resolved;
        self.slides_visited += visited.len() as u64;
        self.patched += 1;
        self.written.take(
            children.iter().zip(walked).collect(),
            Arc::unwrap_or_clone(numbers),
        );
        self.expansions
            .take(root, children.iter().zip(expanded).collect(), rewritten);
        self.replaced.clear();
        for (at, kept) in slides {
            if let Some(asking) = &mut self.asking {
                for (source, ..) in &kept.inputs.numbers {
                    asking.entry(source.clone()).or_default().insert(at);
                }
            }
            let before = self.slides[at].replace(kept);
            self.replaced.extend(before.map(Arc::new));
        }
        for (at, kept) in masters {
            if let Some(outside) = &mut self.outside {
                outside.rerun(at, &kept.out.sites);
            }
            self.masters[at] = Some(kept);
        }
        self.taken.clear();
        self.table = Some(table);
        self.comment_index = comment_index;
        self.tally = tally;
    }
}

impl KeptMaster {
    /// Whether this master, built again, stands where `held`, the one the last build kept, stood
    /// with every other part of the deck as it is: the same theme, color map, slide layouts, what
    /// they give their slides and named files, and a shape run where `held` has one. Neither has a plan of
    /// its own or adds a chart, a diagram or a tag list.
    fn stands_for(&self, held: &KeptMaster) -> bool {
        let alone = |out: &Output| {
            out.plan.is_empty()
                && out.charts.is_empty()
                && out.extended_charts.is_empty()
                && out.diagrams.is_empty()
                && out.tags.is_empty()
        };
        alone(&self.out)
            && alone(&held.out)
            && self.out.sites.is_empty() == held.out.sites.is_empty()
            && self.master.key == held.master.key
            && self.master.rels == held.master.rels
            && self.master.theme == held.master.theme
            && self.master.theme_rels == held.master.theme_rels
            && self.master.master.clr_map == held.master.master.clr_map
            && self.master.layouts == held.master.layouts
            && self.layouts == held.layouts
    }
}

impl Kept {
    /// Whether this slide, built again, stands where `held`, the one the last build kept, stood
    /// with every other part of the deck as it is: it adds as many charts, diagrams, tag lists
    /// and plans, names the same files and slides, and has comments by the same authors and notes
    /// where `held` has.
    fn stands_for(&self, held: &Kept) -> bool {
        let counts = |out: &Output| {
            [
                out.charts.len(),
                out.extended_charts.len(),
                out.diagrams.len(),
                out.tags.len(),
                out.plan.len(),
            ]
        };
        counts(&self.out) == counts(&held.out)
            && self.out.plan.len() <= 1
            && self.slide.key == held.slide.key
            && self.slide.notes.is_some() == held.slide.notes.is_some()
            && self.authors == held.authors
            && self.legacy == held.legacy
            && self.named().eq(held.named())
    }

    /// The files and the slides the relationships of the slide and of the parts it added name, in
    /// order.
    fn named(&self) -> impl Iterator<Item = &RelTarget> {
        let charts = self.out.charts.iter().flat_map(|c| c.all_rels());
        let extended = self.out.extended_charts.iter().flat_map(|c| c.all_rels());
        let diagrams = self.out.diagrams.iter().flat_map(|d| d.all_rels());
        let lists = self.slide.all_rels().into_iter().chain(charts);
        lists
            .chain(extended)
            .chain(diagrams)
            .flatten()
            .map(|rel| &rel.target)
            .filter(|target| {
                matches!(
                    target,
                    RelTarget::Asset(_) | RelTarget::Product(ProductTarget::Unit(_))
                )
            })
    }

    /// Gives each legacy comment the author and the index the one at its place in `held` has: a
    /// deck numbers both over all its slides.
    fn number_comments_as(&mut self, held: &Kept) {
        if self.legacy.is_empty() {
            return;
        }
        let slide = Arc::make_mut(&mut self.slide);
        for (at, ..) in &self.legacy {
            let was = held.slide.legacy_comments.get(*at);
            if let (Some(now), Some(was)) = (slide.legacy_comments.get_mut(*at), was) {
                now.author_id = was.author_id;
                now.idx = was.idx;
            }
        }
    }
}
