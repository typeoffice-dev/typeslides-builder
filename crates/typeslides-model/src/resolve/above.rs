//! The placeholders of the parts above a scope's own, found by what one below them pairs by.
//!
//! Every value a placeholder inherits is looked up through its pair, and a slide and its layout
//! hold as many placeholders as their bytes write. Each tree is therefore gone through once, in
//! document order with groups entered: a placeholder in a group inherits as one at the top level
//! does (`docs/design/model.md`, groups).

use std::collections::HashMap;

use crate::deck::Layout;
use crate::placeholders::index;
use crate::schema::p;

use super::Placed;
use super::pairs::{each_placeholder, master_type, placeholder_type};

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

/// The placeholders a scope's own inherit from.
#[derive(Debug, Default)]
pub(super) struct Above<'a> {
    /// The first of the layout's of each index, for a slide.
    layout: HashMap<i64, Site<'a>>,
    /// The first of the master's of each type, by [`master_type`].
    master: HashMap<p::PlaceholderType, Site<'a>>,
}

impl<'a> Above<'a> {
    /// Those of `layout`, for a slide, and of the master whose slide data is `master`.
    pub(super) fn of(layout: Option<&'a Layout>, master: Option<&'a p::CommonSlideData>) -> Self {
        let mut out = Self::default();
        each_site(layout.and_then(|l| l.layout.c_sld.as_deref()), |site| {
            out.layout.entry(index(site.ph.idx)).or_insert(site);
        });
        each_site(master, |site| {
            out.master
                .entry(master_type(placeholder_type(site.ph)))
                .or_insert(site);
        });
        out
    }

    /// The layout's placeholder a slide's of index `idx` pairs with.
    pub(super) fn on_layout(&self, idx: Option<i64>) -> Option<Site<'a>> {
        self.layout.get(&index(idx)).copied()
    }

    /// The master's placeholder one of type `ty` pairs with.
    pub(super) fn on_master(&self, ty: &p::PlaceholderType) -> Option<Site<'a>> {
        self.master.get(&master_type(ty.clone())).copied()
    }
}
