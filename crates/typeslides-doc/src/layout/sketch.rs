//! The sketched paths of the shapes and pictures whose size the layout sets
//! (`PartPlan::sketches`): an element whose line asks for a sketch (`line.sketch`) is written
//! with the sketched path of the geometry its sketch stores, at its size, as PowerPoint 16.114
//! writes it in `spPr` ([`sketched_own_geometry`]). The registry writes that path for an element
//! stating its size; the layout writes it for a `Box` leaf, a shape it fits to its text and a
//! placeholder taking its frame from its slide layout, at the frame it leaves the element. A
//! placeholder stating no geometry is written with the path of the geometry it inherits, its
//! sketch still storing none, as PowerPoint 16.114 writes it (`sk-ph`). An
//! element left with no width or no height holds the geometry its sketch stores until a build
//! gives it one.
//!
//! Cost of one edit: one path generated for each such element of each part laid out again; a
//! part taken from the build before takes its paths with its other writes.

use std::collections::BTreeSet;

use typecore_model::geometry::{sketch_stores_nothing, sketched_own_geometry, store_geometry};
use typecore_model::schema::a;
use typeslides_model::resolve::{Placed, Scope};
use typeslides_model::schema::p;
use typeslides_registry::layout::PartRef;

use super::LayoutFailure;
use super::tree::entry_at;
use super::write::Write;

/// The width and height `writes` last give the element at `location`, in EMU.
fn written_size(writes: &[Write], location: &[usize]) -> Option<(i64, i64)> {
    writes.iter().rev().find_map(|w| match w {
        Write::Element {
            location: at,
            frame,
        } if at == location => Some((frame.cx, frame.cy)),
        Write::Transform { location: at, xfrm } if at == location => {
            let ext = xfrm.ext.as_deref()?;
            Some((ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0)))
        }
        _ => None,
    })
}

/// The geometry a placeholder `entry` stating none is drawn with: the nearest its slide layout
/// and master state, or the rectangle a placeholder stating none anywhere is drawn as.
pub(crate) fn inherited_geometry(
    scope: &Scope<'_>,
    entry: &p::GroupShapeChoiceChoice,
) -> a::ShapePropertiesChoiceChoice {
    let rect = || {
        a::ShapePropertiesChoiceChoice::PrstGeom(Box::new(a::PresetGeometry2D {
            prst: Some(a::ShapeType::Rect),
            av_lst: Some(Box::default()),
            ..a::PresetGeometry2D::default()
        }))
    };
    let unstated = |sp_pr: &Option<Box<a::ShapeProperties>>| {
        sp_pr.as_deref().map(|sp| {
            Box::new(a::ShapeProperties {
                choice: None,
                ..sp.clone()
            })
        })
    };
    let inherited = match entry {
        p::GroupShapeChoiceChoice::Sp(sp) => {
            let alone = p::Shape {
                sp_pr: unstated(&sp.sp_pr),
                ..(**sp).clone()
            };
            scope
                .shape_properties(&alone)
                .geometry
                .map(|g| g.value.clone())
        }
        p::GroupShapeChoiceChoice::Pic(pic) => {
            let alone = p::Picture {
                sp_pr: unstated(&pic.sp_pr),
                ..(**pic).clone()
            };
            scope
                .picture_properties(&alone)
                .geometry
                .map(|g| g.value.clone())
        }
        _ => None,
    };
    inherited.unwrap_or_else(rect)
}

/// What writing the sketched paths of the shapes and pictures at `sketches` in `tree` (the
/// shape tree of `part`, whose scope is `scope`) writes, after `writes`: each at the size
/// `writes` give it, else at the frame it states or takes from its slide layout.
///
/// # Errors
///
/// [`LayoutFailure::Layout`] for a sketched element whose sketch stores a geometry the
/// generator cannot read, and for a placeholder inheriting the `line` preset, for which
/// PowerPoint 16.114 offers no sketch style: no path is written for either.
pub(super) fn sketch_writes(
    scope: &Scope<'_>,
    tree: &p::GroupShape,
    part: PartRef,
    sketches: &BTreeSet<Vec<usize>>,
    writes: &[Write],
) -> Result<Vec<Write>, LayoutFailure> {
    let mut out = Vec::new();
    for location in sketches {
        // A library call stands where it was written as what it expands to; one written as
        // other than a shape or a picture carries its sketch on the elements it holds, which
        // state their frames.
        let Some(entry) = entry_at(tree, location) else {
            continue;
        };
        let (sp_pr, placed) = match entry {
            p::GroupShapeChoiceChoice::Sp(sp) => (sp.sp_pr.as_deref(), Placed::Shape(sp)),
            p::GroupShapeChoiceChoice::Pic(pic) => (pic.sp_pr.as_deref(), Placed::Picture(pic)),
            _ => continue,
        };
        let Some(sp_pr) = sp_pr else {
            continue;
        };
        let (width, height) = written_size(writes, location)
            .or_else(|| {
                let xfrm = scope.transform(placed)?.value;
                let ext = xfrm.ext.as_deref()?;
                Some((ext.cx.map_or(0, |v| v.0), ext.cy.map_or(0, |v| v.0)))
            })
            .unwrap_or((0, 0));
        let stored = sketch_stores_nothing(sp_pr).then(|| inherited_geometry(scope, entry));
        if let Some(a::ShapePropertiesChoiceChoice::PrstGeom(g)) = &stored
            && g.prst == Some(a::ShapeType::Line)
        {
            return Err(LayoutFailure::Layout(format!(
                "{part:?}: the sketched placeholder at {location:?} inherits the line preset, for \
                 which PowerPoint 16.114 offers no sketch style"
            )));
        }
        let filled = stored.as_ref().map(|g| store_geometry(sp_pr, g));
        let Some(geometry) = sketched_own_geometry(filled.as_ref().unwrap_or(sp_pr), width, height)
        else {
            return Err(LayoutFailure::Layout(format!(
                "{part:?}: the sketch of the element at {location:?} stores no geometry"
            )));
        };
        // The sketch keeps storing nothing: PowerPoint 16.114 wrote a title placeholder stating
        // no geometry, picked 곡선, with the path generated from the geometry it inherits
        // (a rectangle, and an ellipse under a master whose title is one) and a sketch storing
        // no geometry (`testing/powerpoint-probes/sketched-outlines`, `sk-ph`, `sk-ph-ellipse`).
        out.push(Write::Sketch {
            location: location.clone(),
            geometry,
        });
    }
    Ok(out)
}
