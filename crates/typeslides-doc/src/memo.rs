//! The memoized build of a presentation: the shared memo (`typecore_doc::Memo`) building
//! through the presentation's step ([`Slides`]), which keeps between builds what
//! [`SlidesMemo`] holds:
//!
//! - each slide's and each master's part, as `typeslides_registry::build_deck_reusing`
//!   keeps them, so a build writes again only the slides and masters whose nodes or inherited
//!   inputs changed (the lint profile of a module reaches only the slides with an element
//!   written in it); a slide is found by its key, so one inserted, removed or moved before it
//!   leaves it to be taken, and a node whose positions alone moved is taken with its findings
//!   and sites moved to where its elements now stand. The registry keeps too the expansion of
//!   each slide's library components and what the checks over the built deck found of it;
//! - each slide's layout and the drawings of its SmartArt, so a build lays out and draws
//!   again only the slides the registry wrote again or whose master, slide layout,
//!   presentation or fonts changed (`layout::LayoutMemo` states what reaches what);
//! - each slide's hash (`Built::parts`), taken from the build before for a slide that is
//!   the very slide that build held, laid out by the very plan and relating parts of the same
//!   content, so a build hashes the slides it wrote alone, whether or not it took their layout
//!   again (`PartWork::parts_hashed`);
//! - which build left it so, for one that follows an edit to go on from: told that the tree
//!   differs in some children of its root alone, a build makes the slides under those again and
//!   meets no other ([`patched`]);
//! - the deck config and the module profiles the last build read, and the deck config beyond
//!   the versions it pins.
//!
//! The presentation's inputs before evaluation are the deck config and lint profiles, the
//! document variants (`docs/design/deck-inputs.md`, 「문서 변형」), the deck component records
//! and the slide stand-ins a preview evaluates; the registry and the layout do not read a data
//! file (「평가와 출처」).

use std::any::Any;
use std::collections::BTreeSet;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use typecore_author::Product as AuthorProduct;
use typecore_doc::Memo as CoreMemo;
use typecore_doc::variants::apply;
use typecore_doc::{
    BuildRequest, Built, DocError, InputKind, LocalBoxFuture, Overlaid, PartMemo, PartWork,
    PlacedDiagnostic, Product, ProductInputs, VariantCache,
};
use typecore_model::assets::{AssetSource, DocumentFiles};
use typecore_registry::part::PartChanges;
use typecore_registry::variants::VariantSelection;
use typecore_registry::{Bakes, BuildPhase, Child, Diagnostic, Node, Profiles, Replaced};
use typecore_script::{ModuleSources, ProductModules};
use typeslides_author::presentation;
use typeslides_script::PRESENTATION_MODULES;

use crate::changes::changes_between;
use crate::components::{self, is_component_record};
use crate::patch::patched;
use crate::placed::place_diagnostics;
use crate::replaced::hold_replaced;
use crate::same::HashBasis;
use crate::slide_stub::slide_stub;
use crate::slides_memo::{SlidesMemo, SlidesWork};
use crate::variants::PRESENTATION_VARIANTS;
use crate::{
    CONFIG, Checked, DeckConfig, DeckModel, build_parts_stepping, is_query_input, lay_out_stepping,
};

/// The presentation as the memoized build's product: its step builds the slides, masters and
/// layouts of a deck, and its inputs are the deck config, the variants, the deck component
/// records and the slide stand-ins.
pub struct Slides;

/// The memoized build of a presentation: [`build`](crate::build) run again with what the build
/// before it computed from the same input, through [`Slides`].
pub struct Memo(CoreMemo);

impl Default for Memo {
    fn default() -> Self {
        Memo(CoreMemo::new(Arc::new(Slides), Arc::new(Slides)))
    }
}

impl Deref for Memo {
    type Target = CoreMemo;

    fn deref(&self) -> &CoreMemo {
        &self.0
    }
}

impl DerefMut for Memo {
    fn deref_mut(&mut self) -> &mut CoreMemo {
        &mut self.0
    }
}

impl Memo {
    /// The memoized build itself, for an owner that holds it as the shared memo.
    pub fn into_core(self) -> CoreMemo {
        self.0
    }

    /// What the presentation's step keeps.
    fn slides(&self) -> &SlidesMemo {
        self.0
            .part_memo::<SlidesMemo>()
            .expect("a presentation's memo keeps the presentation's step")
    }

    /// The slides of the last build that are not the slide the kept build held at the same
    /// index, by index in order: those whose hash ([`Built::parts`]) it computed, and
    /// those it took from another index. Every other slide is at the index of the kept slide
    /// whose hash it has, so its key, part, plan, notes and the content of each part and file
    /// it relates are that slide's. Empty for a build that gave the kept build again or failed;
    /// every slide for a build with no kept build before it.
    pub fn fresh_slides(&self) -> &[usize] {
        self.slides().fresh_slides()
    }

    /// The slides held for the next build.
    pub fn held_slides(&self) -> usize {
        self.slides().slides.held()
    }

    /// The masters and the expansions of the tree root's grandchildren (slides, slide
    /// layouts) held for the next build.
    pub fn held_registry(&self) -> (usize, usize) {
        let slides = &self.slides().slides;
        (slides.held_masters(), slides.held_expansions())
    }

    /// The corrected pictures the builds computed and put off: an owner editing live sets them
    /// deferred, runs what they put off off its build's thread and completes a deck before
    /// writing it (`typecore_registry::Bakes`, `typecore_registry::complete_bakes`).
    pub fn bakes(&self) -> &Bakes {
        self.slides().slides.bakes()
    }

    /// The corrected pictures remembered for the next build, one per corrected picture of the
    /// last build, and the bytes held of them beside the deck's asset store, at most
    /// `typecore_registry::BAKE_BUDGET` beside the one used last.
    pub fn held_corrected(&self) -> (usize, usize) {
        let bakes = self.bakes();
        (bakes.held(), bakes.held_bytes())
    }

    /// The slide layouts and the diagram drawings held for the next build.
    pub fn held_layouts(&self) -> (usize, usize) {
        let layout = &self.slides().layout;
        (layout.held(), layout.held_drawings())
    }
}

/// What the step's memos counted so far: in units, and of the step's own.
struct Counted {
    units: PartWork,
    step: SlidesWork,
}

impl Counted {
    fn of(memo: &SlidesMemo) -> Self {
        let (slides, layout) = (&memo.slides, &memo.layout);
        let (expanded, reused, moved) = slides.expansions();
        Counted {
            units: PartWork {
                parts_built: slides.built,
                parts_reused: slides.reused,
                parts_moved: slides.moved,
                parts_compared: slides.compared,
                parts_laid_out: layout.laid_out,
                parts_hashed: layout.hashed,
            },
            step: SlidesWork {
                masters_built: slides.masters_built,
                masters_reused: slides.masters_reused,
                subtrees_expanded: expanded,
                subtrees_reused: reused,
                subtrees_moved: moved,
                slide_checks_reused: slides.checks_reused,
                authors_resolved: slides.authors_resolved,
                subtrees_walked: slides.walked(),
                subtrees_visited: slides.visited(),
                children_compared: slides.compared(),
                subtrees_repointed: slides.expansions_repointed(),
                children_sought: slides.children_sought(),
                slides_layout_reused: layout.reused,
                diagrams_drawn: layout.drawn,
                diagrams_reused: layout.drawings_reused,
                slides_visited: slides.slides_visited,
                builds_patched: slides.patched,
                ..SlidesWork::default()
            },
        }
    }

    /// Adds what `memo` counted since these to its own work and to `work`.
    fn add_to(self, memo: &mut SlidesMemo, work: &mut PartWork) {
        let (now, then) = (Counted::of(memo), self);
        let (units, before) = (now.units, then.units);
        work.parts_built += units.parts_built - before.parts_built;
        work.parts_reused += units.parts_reused - before.parts_reused;
        work.parts_moved += units.parts_moved - before.parts_moved;
        work.parts_compared += units.parts_compared - before.parts_compared;
        work.parts_laid_out += units.parts_laid_out - before.parts_laid_out;
        work.parts_hashed += units.parts_hashed - before.parts_hashed;
        let (step, now, before) = (&mut memo.work, now.step, then.step);
        step.masters_built += now.masters_built - before.masters_built;
        step.masters_reused += now.masters_reused - before.masters_reused;
        step.subtrees_expanded += now.subtrees_expanded - before.subtrees_expanded;
        step.subtrees_reused += now.subtrees_reused - before.subtrees_reused;
        step.subtrees_moved += now.subtrees_moved - before.subtrees_moved;
        step.slide_checks_reused += now.slide_checks_reused - before.slide_checks_reused;
        step.authors_resolved += now.authors_resolved - before.authors_resolved;
        step.subtrees_walked += now.subtrees_walked - before.subtrees_walked;
        step.subtrees_visited += now.subtrees_visited - before.subtrees_visited;
        step.children_compared += now.children_compared - before.children_compared;
        step.subtrees_repointed += now.subtrees_repointed - before.subtrees_repointed;
        step.children_sought += now.children_sought - before.children_sought;
        step.slides_layout_reused += now.slides_layout_reused - before.slides_layout_reused;
        step.diagrams_drawn += now.diagrams_drawn - before.diagrams_drawn;
        step.diagrams_reused += now.diagrams_reused - before.diagrams_reused;
        step.slides_visited += now.slides_visited - before.slides_visited;
        step.builds_patched += now.builds_patched - before.builds_patched;
    }
}

/// The build of the whole deck `request` asks for, taking from `memo` every slide whose inputs
/// did not change.
async fn whole(request: BuildRequest<'_>, memo: &mut SlidesMemo) -> Result<Built, DocError> {
    let BuildRequest {
        evaluated,
        files,
        fonts,
        faces,
        findings,
        unchanged,
        preview,
        before,
        assets,
        progress,
        ..
    } = request;
    let SlidesMemo {
        slides,
        lints,
        layout,
        checked,
        ..
    } = memo;
    let read_now;
    let checked = match checked {
        Some(checked) => &*checked,
        None => {
            read_now = Checked::of(files);
            &read_now
        }
    };
    // The modules' syntax lint reads again only the modules the build is told changed.
    lints.modules().unchanged = unchanged.cloned();
    let kept = Some((&mut *slides, &mut *lints));
    let parts = build_parts_stepping(evaluated, files, checked, findings, kept, preview).await;
    let parts = match parts {
        Ok(parts) => parts,
        // It fails with the build's diagnostics, which the memo keeps.
        Err(error) => {
            // The registry kept slides this layout never saw.
            layout.clear();
            return Err(error);
        }
    };
    // The slides and hashes of the build before, which a slide laid out from the same inputs,
    // or the very slide it held, takes the hash of.
    let basis = before.map(HashBasis::of);
    if let Some(progress) = progress {
        progress.set_phase(BuildPhase::LayingOut);
    }
    let reuse = Some((&mut *layout, slides.taken(), basis.as_ref()));
    // It fails with its layout's failure only, which the memo keeps.
    lay_out_stepping(parts, files, fonts, faces, reuse, assets).await
}

impl Product for Slides {
    fn new_memo(&self) -> Box<dyn PartMemo + Send> {
        Box::new(SlidesMemo::default())
    }

    fn build<'a>(
        &'a self,
        request: BuildRequest<'a>,
        memo: &'a mut dyn PartMemo,
        work: &'a mut PartWork,
    ) -> LocalBoxFuture<'a, Result<Built, DocError>> {
        Box::pin(async move {
            let mut request = request;
            let memo = memo
                .as_any_mut()
                .downcast_mut::<SlidesMemo>()
                .expect("the memo hands the presentation's step the memo it made");
            memo.slides.set_progress(request.progress.cloned());
            let (counted, preview) = (Counted::of(memo), request.preview.is_some());
            // What is kept is this build's from here on, and stands by one again at its end.
            let standing = memo.standing.take();
            let built = match patched(&mut request, memo, standing).await {
                Some(built) => Ok(built),
                None => whole(request, memo).await,
            };
            counted.add_to(memo, work);
            memo.standing = match &built {
                Ok(built) if !preview => Some(Arc::clone(&DeckModel::of(built).layout)),
                _ => None,
            };
            built
        })
    }

    fn hold_replaced(
        &self,
        memo: &mut dyn PartMemo,
        was: &Built,
        is: &Built,
        replaced: &mut Replaced,
    ) {
        let memo = memo
            .as_any_mut()
            .downcast_mut::<SlidesMemo>()
            .expect("the memo hands the presentation's step the memo it made");
        memo.slides.hold_replaced(replaced);
        hold_replaced(was, is, memo.fresh_slides(), replaced);
    }

    fn changes(&self, old: &Built, new: &Built) -> PartChanges {
        changes_between(old, new)
    }

    fn place(&self, root: &Node, diagnostics: &[Arc<Diagnostic>]) -> Vec<PlacedDiagnostic> {
        place_diagnostics(root, diagnostics)
    }

    fn release_assets(&self, built: &mut Built, source: &Arc<dyn AssetSource>, budget: usize) {
        // Where the kept build shares its model or its deck with the screens' copy of it, its
        // own deck is made apart from theirs, slides still shared, before its store lets go; a
        // build that is their only holder is changed in place.
        let unique = Arc::get_mut(&mut built.model)
            .and_then(|m| (m as &mut dyn Any).downcast_mut::<DeckModel>());
        match unique {
            Some(model) => {
                let deck = Arc::make_mut(&mut model.deck);
                deck.assets.attach_source(Arc::clone(source));
                deck.assets.release_to(budget);
            }
            None => {
                let model = DeckModel::of(built);
                let mut deck = model.deck.as_ref().clone();
                deck.assets.attach_source(Arc::clone(source));
                deck.assets.release_to(budget);
                built.model = Arc::new(DeckModel {
                    deck: Arc::new(deck),
                    layout: Arc::clone(&model.layout),
                    comments: Arc::clone(&model.comments),
                    comment_index: model.comment_index.clone(),
                    tally: model.tally,
                });
            }
        }
    }
}

/// The presentation's memo, which [`Slides`] makes for every memo it builds through.
fn slides_of(memo: &dyn PartMemo) -> Option<&SlidesMemo> {
    memo.as_any().downcast_ref::<SlidesMemo>()
}

impl ProductInputs for Slides {
    fn author(&self) -> AuthorProduct {
        presentation()
    }

    fn modules(&self) -> &'static dyn ProductModules {
        &*PRESENTATION_MODULES
    }

    fn check(
        &self,
        files: &dyn DocumentFiles,
        memo: &mut dyn PartMemo,
        modules_changed: Option<&BTreeSet<String>>,
    ) -> Profiles {
        let Some(part) = memo.as_any_mut().downcast_mut::<SlidesMemo>() else {
            return Checked::of(files).profiles;
        };
        let checked = match (&part.checked, modules_changed) {
            (Some(last), Some(paths)) => last.updated(files, paths),
            _ => Checked::of(files),
        };
        let profiles = checked.profiles.clone();
        part.checked = Some(checked);
        profiles
    }

    fn overlays(
        &self,
        files: &dyn DocumentFiles,
        memo: &dyn PartMemo,
        selection: &VariantSelection,
        cache: &mut VariantCache,
    ) -> Box<dyn Overlaid> {
        let default = DeckConfig::default();
        let config = slides_of(memo)
            .and_then(|part| part.checked.as_ref())
            .and_then(|checked| checked.config.as_ref().ok())
            .unwrap_or(&default);
        Box::new(apply(
            files,
            &PRESENTATION_VARIANTS,
            config.variants.as_ref(),
            selection,
            cache,
        ))
    }

    fn link<'t>(
        &self,
        files: &dyn DocumentFiles,
        entry: &str,
        modules: &mut ModuleSources,
        tags: &dyn Fn(&str) -> Option<&'t BTreeSet<String>>,
    ) {
        components::link(files, entry, modules, tags);
    }

    fn records(&self, files: &dyn DocumentFiles) -> [u8; 32] {
        components::records_hash(files)
    }

    fn config_kept(&self, files: &dyn DocumentFiles, memo: &mut dyn PartMemo) -> bool {
        let config_now = components::config_of_the_build(files);
        let Some(part) = memo.as_any_mut().downcast_mut::<SlidesMemo>() else {
            return false;
        };
        let kept = part.config.as_ref() == Some(&config_now);
        part.config = Some(config_now);
        kept
    }

    fn kind(&self, path: &str) -> InputKind {
        if is_query_input(path) {
            InputKind::Query
        } else if path == CONFIG {
            InputKind::Config
        } else if is_component_record(path) {
            InputKind::Record
        } else {
            InputKind::Other
        }
    }

    fn holds_file(&self, built: &Built, path: &str) -> bool {
        DeckModel::of(built).deck.assets.contains_key(path)
    }

    fn stand_in(&self, source: &str) -> Option<String> {
        slide_stub(source)
    }

    fn units<'n>(&self, root: &'n Node, out: &mut Vec<&'n Node>) {
        slides_in(root, out);
    }
}

/// The slides of the tree `node` in order: its `Slide` children and those of its sections.
fn slides_in<'n>(node: &'n Node, out: &mut Vec<&'n Node>) {
    for child in &node.children {
        if let Child::Node(n) = child {
            match n.component.as_str() {
                "Slide" => out.push(n),
                "Section" => slides_in(n, out),
                _ => {}
            }
        }
    }
}
