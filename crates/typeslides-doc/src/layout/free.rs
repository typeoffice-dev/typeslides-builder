//! Fitting the text of the shapes a slide asks the build to fit (`autofit`, recorded in the
//! `fits` of the slide's plan): shapes at the top of the slide's shape tree that
//! stand by a frame they state or inherit, placeholders included.
//!
//! A shape is fitted by the same functions a layout leaf is ([`typecore_text::autofit`]),
//! in the frame it states or inherits, and what fitting changes is written into the slide:
//! the settings into its `a:normAutofit`, a resized frame into its `a:xfrm` with the rotation
//! and flips it states or inherits.
//!
//! Every autofit value the source states without asking (a deck PowerPoint saved, read as it
//! is) is kept as stated, as PowerPoint keeps it when it opens the deck; PowerPoint fits
//! after a text change, and the editor's text or frame edit turns the shape's stated values
//! into the request (`docs/design/model.md`, 「자동 맞춤」).
//!
//! Cost of one edit: the requested shapes of the slide laid out again, each measured by
//! itself; nothing of another part is read but the frames and text styles its placeholders
//! inherit.

use std::collections::BTreeSet;

use typecore_model::schema::a;
use typecore_ooxml::value::Emu;
use typecore_registry::layout::PlanKey;
use typecore_text::autofit::{NormalFit, ShapeFrame, fit_shape, fit_text};
use typecore_text::body::MeasureContext;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;

use super::LayoutFailure;
use super::text_leaf::leaf_of;
use super::write::Write;

/// What fitting the requested shapes of `tree` (a slide's shape tree) writes: those at the
/// locations of `fits`.
///
/// # Errors
///
/// [`LayoutFailure::Text`] when a shape's text cannot be resolved.
pub(super) fn fit_requested(
    scope: &Scope<'_>,
    tree: &p::GroupShape,
    fits: &BTreeSet<Vec<usize>>,
    ctx: &mut MeasureContext<'_>,
) -> Result<Vec<Write>, LayoutFailure> {
    let mut writes = Vec::new();
    for location in fits {
        let [i] = location.as_slice() else { continue };
        if let Some(p::GroupShapeChoiceChoice::Sp(sp)) = tree.choice.get(*i) {
            fit_one(scope, sp, location.clone(), ctx, &mut writes)?;
        }
    }
    Ok(writes)
}

/// Fits one free shape: its settings when its text shrinks, its frame when it resizes to
/// its text.
fn fit_one(
    scope: &Scope<'_>,
    sp: &p::Shape,
    location: Vec<usize>,
    ctx: &mut MeasureContext<'_>,
    writes: &mut Vec<Write>,
) -> Result<(), LayoutFailure> {
    let leaf = leaf_of(scope, sp).map_err(|error| LayoutFailure::Text {
        key: PlanKey {
            source: None,
            key: None,
            path: location.clone(),
        },
        error,
    })?;
    let Some(leaf) = leaf.filter(|l| l.shrink || l.fit_shape) else {
        return Ok(());
    };
    let Some(xfrm) = scope.transform(Placed::Shape(sp)) else {
        return Ok(());
    };
    let xfrm = xfrm.value;
    let (Some(off), Some(ext)) = (xfrm.off.as_deref(), xfrm.ext.as_deref()) else {
        return Ok(());
    };
    let before = ShapeFrame {
        x: off.x.map_or(0, |v| v.0),
        y: off.y.map_or(0, |v| v.0),
        cx: ext.cx.map_or(0, |v| v.0),
        cy: ext.cy.map_or(0, |v| v.0),
        rotated: xfrm.rot.is_some_and(|r| r.0 != 0),
    };
    if leaf.shrink {
        let stated = NormalFit::of_request(&leaf.frame.request);
        let fit = fit_text(
            ctx,
            &leaf.frame,
            (before.cx as f64, before.cy as f64),
            stated,
        );
        if fit != stated {
            writes.push(Write::NormalFit { location, fit });
        }
        return Ok(());
    }
    let after = fit_shape(ctx, &leaf.frame, before);
    if after != before {
        // The frame it states or inherits, rotation and flips with it, at the new place.
        let mut xfrm = xfrm.clone();
        xfrm.off = Some(Box::new(a::Point2D {
            x: Some(Emu(after.x)),
            y: Some(Emu(after.y)),
            ..a::Point2D::default()
        }));
        xfrm.ext = Some(Box::new(a::PositiveSize2D {
            cx: Some(Emu(after.cx)),
            cy: Some(Emu(after.cy)),
            ..a::PositiveSize2D::default()
        }));
        writes.push(Write::Transform { location, xfrm });
    }
    Ok(())
}
