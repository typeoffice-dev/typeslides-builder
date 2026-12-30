//! Which placeholder of its layout each placeholder of a slide goes with.
//!
//! PowerPoint pairs the two by `idx` alone (`testing/powerpoint-probes/placeholder-pairs`). A slide
//! is authored for what a layout is for, not for the indexes a template happens to number its
//! placeholders by, so the build gives each placeholder of an authored slide the index of the one
//! it goes with ([`LayoutSlots::assign`]; `docs/design/component-model.md`, 「슬라이드
//! 레이아웃」). A layout change and the fit of a pattern answer by the same rule.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

use crate::graphic_data;
use crate::resolve::{each_placeholder, placeholder_type};
use crate::schema::p::{self, PlaceholderType};

/// The `idx` PowerPoint writes on a slide's placeholder its layout has no counterpart for: it pairs
/// with none of the layout's and takes the master's of its own type.
pub const ORPHAN_INDEX: i64 = 4_294_967_295;

/// The index an `idx` states: the schema's default, 0, where it is absent.
#[must_use]
pub fn index(idx: Option<i64>) -> i64 {
    idx.unwrap_or(0)
}

/// What a placeholder is for: the content a layout's takes, and what a slide's holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaceholderContent {
    /// A slide's title, centred or not.
    Title,
    /// Body text and a subtitle.
    Text,
    Picture,
    Chart,
    Table,
    Diagram,
    Date,
    Footer,
    SlideNumber,
    Header,
    /// Media, an embedded object, or another graphic frame.
    Other,
}

impl PlaceholderContent {
    /// The content a placeholder of type `ty` is for. A shape of the type `obj`, which any content
    /// goes into, holds text.
    #[must_use]
    pub fn of(ty: &PlaceholderType) -> Self {
        use PlaceholderType as T;
        match ty {
            T::Title | T::CtrTitle => Self::Title,
            T::Pic | T::ClipArt => Self::Picture,
            T::Chart => Self::Chart,
            T::Tbl => Self::Table,
            T::Dgm => Self::Diagram,
            T::Dt => Self::Date,
            T::Ftr => Self::Footer,
            T::SldNum => Self::SlideNumber,
            T::Hdr => Self::Header,
            T::Media | T::SldImg => Self::Other,
            T::Body | T::SubTitle | T::Obj | T::Unknown(_) => Self::Text,
        }
    }

    /// The content a graphic frame shows whose graphic data has the URI `uri`.
    #[must_use]
    pub fn of_graphic(uri: Option<&str>) -> Self {
        match uri {
            Some(graphic_data::CHART | graphic_data::EXTENDED_CHART) => Self::Chart,
            Some(graphic_data::TABLE) => Self::Table,
            Some(graphic_data::DIAGRAM) => Self::Diagram,
            _ => Self::Other,
        }
    }

    /// Whether a layout's placeholder of type `ty` takes it: one of the type `obj` takes any
    /// content of a slide's body, every other what it is for.
    #[must_use]
    pub fn goes_into(self, ty: &PlaceholderType) -> bool {
        match ty {
            PlaceholderType::Obj => self.is_of_the_body(),
            ty => Self::of(ty) == self,
        }
    }

    fn is_of_the_body(self) -> bool {
        !matches!(
            self,
            Self::Title | Self::Date | Self::Footer | Self::SlideNumber | Self::Header
        )
    }
}

/// The type and the index of each placeholder of `slide`, in document order with groups entered, a
/// value it leaves out as the schema's default.
#[must_use]
pub fn slide_placeholders(slide: &p::Slide) -> Vec<(PlaceholderType, i64)> {
    let stated = stated(slide.c_sld.as_deref()).into_iter();
    stated.map(|(ty, idx)| (ty, index(idx))).collect()
}

/// The type of each placeholder of a part, and the index it states.
fn stated(c_sld: Option<&p::CommonSlideData>) -> Vec<(PlaceholderType, Option<i64>)> {
    let mut found = Vec::new();
    if let Some(tree) = c_sld.and_then(|c| c.sp_tree.as_deref()) {
        each_placeholder(tree, &mut |_, node| {
            found.extend(node.placeholder().map(|ph| (placeholder_type(ph), ph.idx)));
        });
    }
    found
}

/// A placeholder of a layout that a slide's can go with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutSlot {
    pub ty: PlaceholderType,
    pub idx: i64,
}

/// A placeholder of a slide, as it looks for the one of its layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sought {
    pub ty: PlaceholderType,
    pub idx: Option<i64>,
    /// What it holds; none for content of the slide's body that is not told apart further.
    pub holds: Option<PlaceholderContent>,
    /// Whether it states a box of its own, and so is drawn without one of the layout's.
    pub placed: bool,
    /// Whether it goes where its index says and nowhere else, as one a file states does.
    pub stated: bool,
}

impl Sought {
    /// An authored shape of the placeholder type `ty` without a box of its own.
    #[must_use]
    pub fn shape(ty: PlaceholderType, idx: Option<i64>) -> Self {
        Sought {
            holds: Some(PlaceholderContent::of(&ty)),
            ty,
            idx,
            placed: false,
            stated: false,
        }
    }

    fn goes_into(&self, slot: &LayoutSlot) -> bool {
        match self.holds {
            Some(content) => content.goes_into(&slot.ty),
            None => PlaceholderContent::of(&slot.ty).is_of_the_body(),
        }
    }
}

/// The placeholders of a layout that a slide's can go with: the first of each index, in document
/// order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayoutSlots {
    slots: Vec<LayoutSlot>,
    by_idx: BTreeMap<i64, usize>,
}

impl LayoutSlots {
    /// Those of `layout`, with the placeholders in its groups.
    #[must_use]
    pub fn of(layout: &p::SlideLayout) -> Self {
        stated(layout.c_sld.as_deref()).into_iter().collect()
    }

    /// Each of them, in document order.
    pub fn iter(&self) -> impl Iterator<Item = &LayoutSlot> {
        self.slots.iter()
    }

    /// The one PowerPoint pairs a slide's placeholder of index `idx` with.
    #[must_use]
    pub fn pair(&self, idx: Option<i64>) -> Option<&LayoutSlot> {
        self.at(idx).map(|at| &self.slots[at])
    }

    fn at(&self, idx: Option<i64>) -> Option<usize> {
        self.by_idx.get(&index(idx)).copied()
    }

    /// The one each placeholder of a slide goes with, in the order of `sought`, which is the
    /// slide's: the one of its index and its type; else the one of its index, when that takes what
    /// it holds and no other goes there; else the first of its type no other goes with; else, for
    /// one without a box of its own, the first that takes what it holds and no other goes with.
    /// None for one that finds nothing so and keeps the index it states, and for one of
    /// [`ORPHAN_INDEX`].
    #[must_use]
    pub fn assign<'s>(&self, sought: &'s [Sought]) -> Vec<Option<&LayoutSlot>> {
        let mut free = Free {
            slots: &self.slots,
            taken: vec![false; self.slots.len()],
        };
        let mut out: Vec<Option<usize>> = Vec::with_capacity(sought.len());
        for of in sought {
            let own = self.at(of.idx);
            let own = own.filter(|at| of.stated || self.slots[*at].ty == of.ty);
            if let Some(at) = own {
                free.taken[at] = true;
            }
            out.push(own);
        }
        let mut open: Vec<usize> = (0..sought.len())
            .filter(|i| out[*i].is_none())
            .filter(|i| !sought[*i].stated && sought[*i].idx != Some(ORPHAN_INDEX))
            .collect();
        let mut settle = |find: &mut dyn FnMut(&'s Sought) -> Option<usize>| {
            open.retain(|i| {
                out[*i] = find(&sought[*i]);
                out[*i].is_none()
            });
        };
        settle(&mut |of| {
            let at = self.at(of.idx)?;
            free.take(at, |slot| of.goes_into(slot)).then_some(at)
        });
        let mut from = HashMap::new();
        settle(&mut |of| free.first(&mut from, &of.ty, |slot| slot.ty == of.ty));
        let mut from = HashMap::new();
        settle(&mut |of| {
            let wanted = |slot: &LayoutSlot| of.goes_into(slot);
            let found = (!of.placed).then(|| free.first(&mut from, of.holds, wanted));
            found.flatten()
        });
        out.into_iter()
            .map(|at| at.map(|at| &self.slots[at]))
            .collect()
    }
}

impl FromIterator<(PlaceholderType, Option<i64>)> for LayoutSlots {
    /// The types and the `idx` of a layout's placeholders, in document order.
    fn from_iter<I: IntoIterator<Item = (PlaceholderType, Option<i64>)>>(found: I) -> Self {
        let mut out = Self::default();
        for (ty, idx) in found {
            let idx = index(idx);
            if idx == ORPHAN_INDEX || out.by_idx.contains_key(&idx) {
                continue;
            }
            out.by_idx.insert(idx, out.slots.len());
            out.slots.push(LayoutSlot { ty, idx });
        }
        out
    }
}

/// The placeholders of a layout and which of them one of the slide goes with already.
struct Free<'s> {
    slots: &'s [LayoutSlot],
    taken: Vec<bool>,
}

impl Free<'_> {
    /// Takes the one at `at` when it is free and `wanted` says so.
    fn take(&mut self, at: usize, wanted: impl Fn(&LayoutSlot) -> bool) -> bool {
        let takes = !self.taken[at] && wanted(&self.slots[at]);
        self.taken[at] |= takes;
        takes
    }

    /// Takes the first free one `wanted` says so of. `from` holds where the last search for `key`,
    /// which stands for `wanted`, ended: what it went past is taken or not wanted, so all the
    /// searches of a slide go over the layout once for each key.
    fn first<K: Eq + Hash>(
        &mut self,
        from: &mut HashMap<K, usize>,
        key: K,
        wanted: impl Fn(&LayoutSlot) -> bool,
    ) -> Option<usize> {
        let next = from.entry(key).or_default();
        let found = (*next..self.slots.len()).find(|at| self.take(*at, &wanted));
        *next = found.map_or(self.slots.len(), |at| at + 1);
        found
    }
}
