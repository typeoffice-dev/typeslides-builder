//! The placeholders of the parts above a scope's own, found by what one below them pairs by.
//!
//! Every value a placeholder inherits is looked up through its pair, and a slide and its layout
//! hold as many placeholders as their bytes write. Each tree is therefore gone through once, in
//! document order with groups entered: a placeholder in a group inherits as one at the top level
//! does (`docs/design/model.md`, groups).

use std::collections::{BTreeMap, HashMap};

use crate::deck::Layout;
use crate::schema::p;

use super::{Placed, each_placeholder, master_type, placeholder_type};

/// A placeholder found on a layout or master.
#[derive(Debug, Clone, Copy)]
pub(super) struct Site<'a> {
    pub ph: &'a p::Placeholder,
    pub node: Placed<'a>,
}

/// Calls `each` with every placeholder of a part.
fn each_site<'a>(c_sld: Option<&'a p::CommonSlideData>, mut each: impl FnMut(Site<'a>)) {
    let Some(tree) = c_sld.and_then(|c| c.sp_tree.as_deref()) else {
        return;
    };
    each_placeholder(tree, &mut |_, node| {
        if let Some(ph) = node.placeholder() {
            each(Site { ph, node });
        }
    });
}

/// The placeholders of a layout, as the placeholders of its slides pair with them.
#[derive(Debug, Default)]
pub struct LayoutPlaceholders<'l> {
    by_idx: BTreeMap<i64, Site<'l>>,
    by_type: HashMap<p::PlaceholderType, Site<'l>>,
}

impl<'l> LayoutPlaceholders<'l> {
    #[must_use]
    pub fn of(layout: &'l Layout) -> Self {
        let mut out = Self::default();
        each_site(layout.layout.c_sld.as_deref(), |site| {
            if let Some(idx) = site.ph.idx {
                out.by_idx.entry(idx).or_insert(site);
            }
            out.by_type.entry(placeholder_type(site.ph)).or_insert(site);
        });
        out
    }

    /// The placeholder of the layout a slide placeholder `ph` pairs with: the first of the same
    /// `idx`, else the first of the same type (an absent `type` is `obj`). A slide that changes
    /// its layout pairs its placeholders with the new layout's by this rule
    /// (`docs/design/component-model.md`, 「슬라이드 레이아웃」).
    #[must_use]
    pub fn pair(&self, ph: &p::Placeholder) -> Option<&'l p::Placeholder> {
        self.site(&placeholder_type(ph), ph.idx).map(|site| site.ph)
    }

    /// [`Self::pair`] for a placeholder of type `ty` and index `idx`, with the node that holds
    /// the placeholder.
    pub(super) fn site(&self, ty: &p::PlaceholderType, idx: Option<i64>) -> Option<Site<'l>> {
        idx.and_then(|idx| self.by_idx.get(&idx))
            .or_else(|| self.by_type.get(ty))
            .copied()
    }
}

/// The placeholders a scope's own inherit from.
#[derive(Debug, Default)]
pub(super) struct Above<'a> {
    /// The layout's, for a slide.
    pub layout: LayoutPlaceholders<'a>,
    /// The first of the master's of each type, by [`master_type`].
    master: HashMap<p::PlaceholderType, Site<'a>>,
}

impl<'a> Above<'a> {
    /// Those of `layout`, for a slide, and of the master whose slide data is `master`.
    pub(super) fn of(layout: Option<&'a Layout>, master: Option<&'a p::CommonSlideData>) -> Self {
        let mut out = Self {
            layout: layout.map(LayoutPlaceholders::of).unwrap_or_default(),
            master: HashMap::new(),
        };
        each_site(master, |site| {
            out.master
                .entry(master_type(placeholder_type(site.ph)))
                .or_insert(site);
        });
        out
    }

    /// The master's placeholder one of type `ty` pairs with.
    pub(super) fn on_master(&self, ty: p::PlaceholderType) -> Option<Site<'a>> {
        self.master.get(&master_type(ty)).copied()
    }
}
