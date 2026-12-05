//! The text leaves of a part's layout: each shape's text body as a request
//! (`typeslides_text::leaf`), keyed by where the shape stands in its tree.

use std::collections::BTreeMap;

use typecore_layout::LayoutNode;
use typecore_registry::layout::{Element, PlanKey};
pub(crate) use typecore_text::autofit::{measure_box, measure_lines};
pub(crate) use typecore_text::leaf::TextLeaf;
use typeslides_model::resolve::Scope;
use typeslides_model::schema::p;
pub(crate) use typeslides_text::leaf::leaf_of;

use super::tree::entry_at;
use super::{LayoutFailure, walk_leaves};

/// Every text body's request, whether it shrinks to fit, and its geometry.
pub(super) fn collect_requests(
    node: &LayoutNode<PlanKey, Element>,
    scope: &Scope<'_>,
    tree: &p::GroupShape,
    out: &mut BTreeMap<Vec<usize>, TextLeaf>,
    failure: &mut Option<LayoutFailure>,
) {
    walk_leaves(node, &mut |key, el| {
        let Some(p::GroupShapeChoiceChoice::Sp(shape)) = entry_at(tree, &el.location) else {
            return;
        };
        match leaf_of(scope, shape) {
            Ok(Some(leaf)) => {
                out.insert(el.location.clone(), leaf);
            }
            Ok(None) => {}
            Err(error) => {
                failure.get_or_insert(LayoutFailure::Text {
                    key: key.clone(),
                    error,
                });
            }
        }
    });
}
