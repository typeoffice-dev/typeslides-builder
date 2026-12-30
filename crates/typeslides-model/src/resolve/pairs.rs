//! What a placeholder takes after: the one of the layout and the one of the master it pairs with.
//!
//! PowerPoint 16.114 pairs a slide's placeholder with the first of its layout of the same `idx`,
//! whatever the types of the two; an absent `idx` is 0. The type of the layout's then chooses the
//! master's placeholder, by [`master_type`], and the text style the words end in. A slide's
//! placeholder its layout holds no index for takes nothing of the master's, and one of
//! [`ORPHAN_INDEX`] takes the master's of its own type
//! (`testing/powerpoint-probes/placeholder-pairs`).

use typecore_model::resolve::{Applied, Source};
use typecore_model::schema::a;

use super::above::Site;
use super::{MasterTextStyle, Placed, Scope, stage};
use crate::placeholders::{LayoutSlots, ORPHAN_INDEX, Sought};
use crate::schema::p;

/// The paired placeholders, each with the key of the part it is on.
#[derive(Debug, Clone, Default)]
pub(super) struct Pairs<'a> {
    pub layout: Option<(&'a str, Site<'a>)>,
    pub master: Option<(&'a str, Site<'a>)>,
    /// The type that chooses the text style: the paired layout placeholder's, else the
    /// placeholder's own.
    pub ty: Option<p::PlaceholderType>,
}

/// The placeholders of the layout and of the master that one of a slide takes after.
#[derive(Debug, Clone, Copy, Default)]
pub struct PlaceholdersAbove<'a> {
    pub layout: Option<Placed<'a>>,
    pub master: Option<Placed<'a>>,
}

impl<'a> Scope<'a> {
    /// The placeholders of the parts above that `node` takes after: none for a node that is no
    /// placeholder and for one that pairs with nothing.
    pub fn placeholders_above(&self, node: Placed<'_>) -> PlaceholdersAbove<'a> {
        let pairs = node.placeholder().map(|ph| self.pairs(ph));
        let pairs = pairs.unwrap_or_default();
        PlaceholdersAbove {
            layout: pairs.layout.map(|(_, site)| site.node),
            master: pairs.master.map(|(_, site)| site.node),
        }
    }

    /// The placeholders a placeholder on this scope's part inherits from, nearest first.
    pub(super) fn pairs(&self, ph: &p::Placeholder) -> Pairs<'a> {
        self.pairs_of(placeholder_type(ph), ph.idx)
    }

    /// [`pairs`](Self::pairs) for a placeholder of type `own` and index `idx`.
    ///
    /// A layout placeholder, and a notes page's, which has no layout, pair with the master's by
    /// type alone: a master numbers its `idx` its own way (PowerPoint writes a notes page's body
    /// as `idx="1"` and the master's as `idx="3"`, whose `idx="1"` is its date, and prints the
    /// body in the master body's box).
    fn pairs_of(&self, own: p::PlaceholderType, idx: Option<i64>) -> Pairs<'a> {
        let of_layout = self.slide.and(self.layout);
        if let Some(layout) = of_layout
            && let Some(site) = self.above.on_layout(idx)
        {
            let ty = placeholder_type(site.ph);
            return Pairs {
                layout: Some((layout.key.as_str(), site)),
                master: self.on_master(&ty),
                ty: Some(ty),
            };
        }
        let alone = of_layout.is_some() && idx != Some(ORPHAN_INDEX);
        Pairs {
            layout: None,
            master: (!alone).then(|| self.on_master(&own)).flatten(),
            ty: Some(own),
        }
    }

    /// The master's placeholder one of type `ty` pairs with, with the master's key; none for a
    /// node of the master itself.
    fn on_master(&self, ty: &p::PlaceholderType) -> Option<(&'a str, Site<'a>)> {
        let site = self.above.on_master(ty)?;
        Some((self.master.key(), site))
    }

    /// The placeholders of this scope's slide its layout holds none to pair with, in document
    /// order: they inherit nothing of the layout and the master, and PowerPoint draws them with
    /// what they state alone (`docs/design/agent-authoring.md`, `placeholder-unpaired`). One of
    /// [`ORPHAN_INDEX`], which takes the master's, is not among them. A layout or master scope has
    /// none.
    pub fn unpaired_placeholders(&self) -> Vec<&'a p::Placeholder> {
        self.unpaired().map(|(_, ph)| ph).collect()
    }

    /// Where the placeholders of [`unpaired_placeholders`](Self::unpaired_placeholders) stand:
    /// each one's location in the slide's shape tree, the places of its children from the top.
    pub fn unpaired_locations(&self) -> Vec<Vec<usize>> {
        self.unpaired().map(|(location, _)| location).collect()
    }

    fn unpaired(&self) -> impl Iterator<Item = (Vec<usize>, &'a p::Placeholder)> {
        let slide = self.slide.filter(|_| self.layout.is_some());
        located_placeholders(slide.and_then(|slide| slide.c_sld()))
            .into_iter()
            .filter(|(_, ph)| {
                ph.idx != Some(ORPHAN_INDEX) && self.above.on_layout(ph.idx).is_none()
            })
    }

    /// The placeholder `node` pairs with on the part right above its own, whose values it takes
    /// where it states none: the layout's for one on a slide, the slide master's for one on a
    /// layout, the notes master's for one on a notes page. None on a master, for a node that is
    /// not a placeholder, and for one that pairs with nothing there.
    pub fn pair(&self, node: Placed<'a>) -> Option<&'a p::Placeholder> {
        let pairs = self.pairs(node.placeholder()?);
        let above = match (self.slide, self.layout) {
            (Some(_), Some(_)) => pairs.layout,
            _ => pairs.master,
        };
        above.map(|(_, site)| site.ph)
    }

    /// The placeholders of this scope's layout, in document order.
    pub fn layout_placeholders(&self) -> Vec<&'a p::Placeholder> {
        let c_sld = self.layout.and_then(|l| l.layout.c_sld.as_deref());
        let located = located_placeholders(c_sld);
        located.into_iter().map(|(_, ph)| ph).collect()
    }

    /// A placeholder-bearing node's position and size: its own `a:xfrm`, else its paired
    /// layout placeholder's, else its paired master placeholder's. A node that is not a
    /// placeholder inherits none.
    pub fn transform(&self, node: Placed<'a>) -> Option<Applied<'a, &'a a::Transform2D>> {
        if let Some(own) = node.xfrm() {
            return Some(Applied::new(own, Source::Own));
        }
        self.inherited_transform(node)
    }

    /// The position and size of the placeholder of this scope's layout that an authored one of
    /// type `ty` and index `idx` goes to ([`LayoutSlots::assign`]), else of the master's of that
    /// type. A `Box`'s `area` lays its content out in this frame
    /// (`docs/design/component-model.md`, 「슬라이드 레이아웃」).
    pub fn placeholder_transform(
        &self,
        ty: p::PlaceholderType,
        idx: Option<i64>,
    ) -> Option<Applied<'a, &'a a::Transform2D>> {
        let slots = self.layout.map(|l| LayoutSlots::of(&l.layout));
        let sought = Sought::shape(ty.clone(), idx);
        let slot = slots.as_ref().and_then(|slots| slots.assign(&[sought])[0]);
        self.applied_transform(match slot {
            Some(slot) => self.pairs_of(ty, Some(slot.idx)),
            None => Pairs {
                layout: None,
                master: self.on_master(&ty),
                ty: Some(ty),
            },
        })
    }

    /// The position and size a placeholder takes when it states none of its own: its paired
    /// layout placeholder's, else its paired master placeholder's. `None` for a node that is
    /// not a placeholder or whose pairs state none.
    pub fn inherited_transform(&self, node: Placed<'a>) -> Option<Applied<'a, &'a a::Transform2D>> {
        self.applied_transform(self.pairs(node.placeholder()?))
    }

    /// The paired layout placeholder's position and size, else the paired master's.
    fn applied_transform(&self, pairs: Pairs<'a>) -> Option<Applied<'a, &'a a::Transform2D>> {
        pairs
            .layout
            .and_then(|(key, site)| {
                site.node
                    .xfrm()
                    .map(|x| Applied::new(x, stage::layout(key)))
            })
            .or_else(|| {
                pairs.master.and_then(|(key, site)| {
                    site.node
                        .xfrm()
                        .map(|x| Applied::new(x, stage::master(key)))
                })
            })
    }
}

/// Calls `each` with every element of `tree` that is a placeholder and its place there (the
/// indexes of the groups around it, then its own), in document order with groups entered.
pub fn each_placeholder<'a>(tree: &'a p::GroupShape, each: &mut dyn FnMut(&[usize], Placed<'a>)) {
    fn walk<'a>(
        group: &'a p::GroupShape,
        place: &mut Vec<usize>,
        each: &mut dyn FnMut(&[usize], Placed<'a>),
    ) {
        for (at, child) in group.choice.iter().enumerate() {
            place.push(at);
            match child {
                p::GroupShapeChoiceChoice::GrpSp(g) => walk(g, place, each),
                child => {
                    if let Some(node) = Placed::of(child)
                        && node.placeholder().is_some()
                    {
                        each(place, node);
                    }
                }
            }
            place.pop();
        }
    }
    walk(tree, &mut Vec::new(), each);
}

/// Every placeholder of a part's shape tree with its location there, in document order with
/// groups entered.
fn located_placeholders(c_sld: Option<&p::CommonSlideData>) -> Vec<(Vec<usize>, &p::Placeholder)> {
    let mut out = Vec::new();
    if let Some(tree) = c_sld.and_then(|c| c.sp_tree.as_deref()) {
        each_placeholder(tree, &mut |at, node| {
            out.extend(node.placeholder().map(|ph| (at.to_vec(), ph)));
        });
    }
    out
}

/// A placeholder's type; an absent `type` is `obj`, the schema's default.
#[must_use]
pub fn placeholder_type(ph: &p::Placeholder) -> p::PlaceholderType {
    ph.type_.clone().unwrap_or(p::PlaceholderType::Obj)
}

/// The master placeholder type a layout placeholder of this type pairs with. A master
/// holds the title, body, date, footer, slide number and header placeholders, so a
/// centred title takes the title and every type that holds content takes the body.
pub(super) fn master_type(ty: p::PlaceholderType) -> p::PlaceholderType {
    use p::PlaceholderType as T;
    match ty {
        T::CtrTitle | T::Title => T::Title,
        T::SubTitle | T::Obj | T::Chart | T::Tbl | T::ClipArt | T::Dgm | T::Media | T::Pic => {
            T::Body
        }
        // A type the schema does not list pairs only with the same type.
        T::Body | T::Dt | T::SldNum | T::Ftr | T::Hdr | T::SldImg | T::Unknown(_) => ty,
    }
}

/// The master text style a placeholder of this type takes; `None` for a date, a header, a
/// footer, a slide number and a node that is no placeholder, which take the presentation's
/// default text style.
pub(super) fn master_text_style(ty: Option<p::PlaceholderType>) -> Option<MasterTextStyle> {
    match ty.map(master_type)? {
        p::PlaceholderType::Title => Some(MasterTextStyle::Title),
        p::PlaceholderType::Body | p::PlaceholderType::SldImg => Some(MasterTextStyle::Body),
        _ => None,
    }
}
