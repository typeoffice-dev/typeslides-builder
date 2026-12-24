//! What the memoized build keeps of the presentation's own step ([`SlidesMemo`]): the slides
//! and masters the registry built, the lint findings, each slide's layout and diagram drawings,
//! the deck config the last build read, with the work only that step counts ([`SlidesWork`]).

use std::any::Any;
use std::sync::Arc;

use typecore_doc::PartMemo;
use typecore_registry::Bakes;
use typeslides_registry::SlideMemo;
use typeslides_registry::structure::DeckStructure;

use crate::Checked;
use crate::layout::{LayoutInfo, LayoutMemo};
use crate::lint::LintMemo;

/// The work of the presentation's own step: the masters, the expansions of the tree root's
/// grandchildren, the slide checks, the layouts and the diagram drawings it built or took.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SlidesWork {
    /// Masters written by the registry.
    pub masters_built: u64,
    /// Masters taken from the build before.
    pub masters_reused: u64,
    /// Grandchildren of the tree's root (slides, slide layouts) whose library components
    /// were expanded.
    pub subtrees_expanded: u64,
    /// Grandchildren of the tree's root whose expansion was taken from the build before.
    pub subtrees_reused: u64,
    /// Grandchildren of the tree's root whose expansion was taken from the build before with
    /// its positions moved.
    pub subtrees_moved: u64,
    /// Root grandchildren whose written tree the registry's lint rules walked; the others'
    /// findings were taken from the build before.
    pub subtrees_walked: u64,
    /// Root grandchildren the registry visited one by one; the grandchildren of a child of
    /// the root taken whole are not visited.
    pub subtrees_visited: u64,
    /// Children of the tree's root the registry compared node by node with the child the
    /// build before kept, the child not being that very node: the children an edit wrote, and
    /// every child of a tree evaluated anew.
    pub children_compared: u64,
    /// Kept expansions of the tree root's grandchildren that took the grandchild this build
    /// wrote as their written node in place of an equal one of a tree evaluated before: those
    /// under a child an edit wrote, and every one after an evaluation that made the tree anew.
    pub subtrees_repointed: u64,
    /// Children of the tree's root sought by path among the children the build before kept,
    /// the others found where they stood: every child of a root whose children do not stand
    /// where they stood (a slide added, removed or moved).
    pub children_sought: u64,
    /// Modules whose syntax lint ran; the others' findings were taken from the build before.
    pub modules_linted: u64,
    /// Root grandchildren `library-first` read; the others' findings were taken from the
    /// build before.
    pub subtrees_linted: u64,
    /// Slides the checks over the built deck read from what the build before found of them,
    /// placeholders included.
    pub slide_checks_reused: u64,
    /// Comment authors resolved by name: those of the slides built.
    pub authors_resolved: u64,
    /// Slides whose layout was taken from the build before.
    pub slides_layout_reused: u64,
    /// SmartArt drawings made.
    pub diagrams_drawn: u64,
    /// SmartArt drawings taken from the build before.
    pub diagrams_reused: u64,
    /// Slides the registry looked at one by one: every slide of a build of the whole deck, and
    /// of one that followed an edit the slides the edit wrote, with those beside them whose
    /// morphs pair with theirs.
    pub slides_visited: u64,
    /// Builds that followed an edit, meeting no other slide.
    pub builds_patched: u64,
}

/// What the memoized build keeps of the presentation's own step between builds.
#[derive(Default)]
pub struct SlidesMemo {
    /// Each slide's and each master's part, as the registry keeps them.
    pub(crate) slides: SlideMemo,
    /// What `library-first` found under each grandchild of the tree's root.
    pub(crate) lints: LintMemo,
    /// Each slide's layout and diagram drawings.
    pub(crate) layout: LayoutMemo,
    /// The deck config and module profiles the last build read.
    pub(crate) checked: Option<Checked>,
    /// The deck config as the last build read it, beyond the versions it pins
    /// ([`crate::components::config_beyond_versions`]).
    pub(crate) config: Option<String>,
    /// The counts the builds added up; the lint counts are read from the lint memo.
    pub(crate) work: SlidesWork,
    /// The layout of the build that left what is kept here: between that build's end and the
    /// next one's start, what is kept stands by the deck laid out so. `None` after a build that
    /// failed, was a preview or was let go before its end.
    pub(crate) standing: Option<Arc<LayoutInfo>>,
}

impl SlidesMemo {
    /// The slides of the last build that are not the slide the kept build held at the same
    /// index, by index in order ([`Memo::fresh_slides`](crate::Memo::fresh_slides)).
    pub fn fresh_slides(&self) -> &[usize] {
        &self.layout.fresh
    }

    /// The deck structure the last build read, as it kept it: the sections, the slides with
    /// their numbers and titles, and the footnotes. `None` before the first build; after a
    /// build that failed, the structure of the tree that did not build.
    pub fn structure(&self) -> Option<&DeckStructure> {
        self.slides.structure()
    }

    /// The work the step did so far.
    pub fn work(&self) -> SlidesWork {
        SlidesWork {
            subtrees_linted: self.lints.linted,
            modules_linted: self.lints.modules_linted(),
            ..self.work
        }
    }
}

impl PartMemo for SlidesMemo {
    fn held(&self) -> usize {
        self.slides.held()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn bakes(&self) -> Option<&Bakes> {
        Some(self.slides.bakes())
    }

    fn begin_build(&mut self) {
        self.layout.fresh.clear();
    }

    fn inputs_changed(&mut self) {
        self.layout.clear();
    }

    fn fork(&self) -> Box<dyn PartMemo + Send> {
        Box::new(SlidesMemo {
            slides: self.slides.fork(),
            lints: self.lints.fork(),
            layout: self.layout.fork(),
            checked: self.checked.clone(),
            config: self.config.clone(),
            work: SlidesWork::default(),
            standing: self.standing.clone(),
        })
    }
}
