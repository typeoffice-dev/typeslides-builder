//! The presentation's parts of a layout plan: where a laid-out part is in the deck and the
//! placeholder area a `Box` takes its frame from (`docs/design/components.md`, layout and
//! absolute frames). The plans themselves, the layout props and the identities of a layout tree
//! are typecore-registry's ([`typecore_registry::layout`]).

/// Where a laid-out part is in the deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PartRef {
    Master(usize),
    Layout {
        master: usize,
        layout: usize,
    },
    Slide(usize),
    /// The deck's notes master, which every notes page inherits from.
    NotesMaster,
    /// The deck's handout master.
    HandoutMaster,
}

/// The placeholder of a slide's layout a `Box` takes the frame of (`area`), by its type and
/// index, paired as a slide placeholder pairs (`docs/design/component-model.md`, 「슬라이드
/// 레이아웃」).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    pub placeholder: String,
    pub idx: Option<u32>,
}
