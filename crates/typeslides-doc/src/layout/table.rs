//! A table graphic frame measured by its rows' text (`typeslides_text::table`, which the
//! renderer draws the rows at). A frame the layout gives another width scales every column
//! by the same factor, and the scaled widths are written back, so the grid PowerPoint lays
//! the table out from is the frame's.

use std::collections::BTreeMap;

use typecore_layout::LayoutNode;
use typecore_model::schema::a;
use typecore_registry::layout::{Element, PlanKey};
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;
use typeslides_text::table::TableGrid;

use super::tree::entry_at;
use super::{LayoutFailure, walk_leaves};

/// The table a graphic frame shows, if it shows one.
pub(crate) fn table_of(frame: &p::GraphicalObjectFrame) -> Option<&a::Table> {
    frame
        .graphic
        .as_deref()?
        .graphic_data
        .as_deref()?
        .content
        .iter()
        .find_map(|c| match c {
            a::GraphicalObjectDataContentChoice::Tbl(t) => Some(t.as_ref()),
            _ => None,
        })
}

/// The table a graphic frame shows, to write into.
pub(super) fn table_of_mut(frame: &mut p::GraphicalObjectFrame) -> Option<&mut a::Table> {
    frame
        .graphic
        .as_deref_mut()?
        .graphic_data
        .as_deref_mut()?
        .content
        .iter_mut()
        .find_map(|c| match c {
            a::GraphicalObjectDataContentChoice::Tbl(t) => Some(t.as_mut()),
            _ => None,
        })
}

/// Every table graphic frame's grid and cell words.
pub(super) fn collect_tables<'a>(
    node: &LayoutNode<PlanKey, Element>,
    scope: &Scope<'a>,
    tree: &'a p::GroupShape,
    out: &mut BTreeMap<Vec<usize>, TableGrid>,
    failure: &mut Option<LayoutFailure>,
) {
    walk_leaves(node, &mut |key, el| {
        let Some(p::GroupShapeChoiceChoice::GraphicFrame(frame)) = entry_at(tree, &el.location)
        else {
            return;
        };
        let Some(table) = table_of(frame) else {
            return;
        };
        match TableGrid::new(scope, table) {
            Ok(leaf) => {
                out.insert(el.location.clone(), leaf);
            }
            Err(error) => {
                failure.get_or_insert(LayoutFailure::Text {
                    key: key.clone(),
                    error,
                });
            }
        }
    });
}
