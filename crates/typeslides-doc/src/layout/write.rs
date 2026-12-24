//! Writing a part's frames and font scales into the deck.

use typecore_layout::Frame;
use typecore_model::schema::a;
use typecore_ooxml::value::{Emu, Percent};
use typecore_text::autofit::{FULL_SCALE, NormalFit};
use typeslides_model::deck::Deck;
use typeslides_model::schema::p;
use typeslides_registry::layout::PartRef;

use super::LayoutFailure;
use super::table::table_of_mut;
use super::tree::{entry_at_mut, tree_of_mut};

/// A frame to write, and where.
#[derive(Debug, Clone)]
pub(super) enum Write {
    Element {
        location: Vec<usize>,
        frame: Frame,
    },
    Group {
        location: Vec<usize>,
        frame: Frame,
    },
    /// A shape's whole `a:xfrm`: a free shape resized to its text, its rotation and flips
    /// kept, those it inherited included when it stated no frame of its own.
    Transform {
        location: Vec<usize>,
        xfrm: a::Transform2D,
    },
    /// A connector's box between the two shapes it names, and the geometry of its route when
    /// the build chooses its turns.
    Connector {
        location: Vec<usize>,
        xfrm: a::Transform2D,
        geometry: Option<a::ShapePropertiesChoiceChoice>,
    },
    /// The settings a shrinking text takes (`a:normAutofit`).
    NormalFit {
        location: Vec<usize>,
        fit: NormalFit,
    },
    /// A table's column widths and row heights, in EMU.
    Table {
        location: Vec<usize>,
        columns: Vec<i64>,
        rows: Vec<i64>,
    },
    /// A sketched shape's or picture's own geometry: the sketched path at the frame the layout
    /// leaves it, or the geometry its sketch stores when that frame has no width or no height.
    Sketch {
        location: Vec<usize>,
        geometry: a::ShapePropertiesChoiceChoice,
    },
}

/// `sizes` in whole EMU summing to `total`: each rounded to the nearest, the last taking
/// what the rounding left over.
pub(super) fn whole_emu(sizes: &[f64], total: i64) -> Vec<i64> {
    let mut out: Vec<i64> = sizes.iter().map(|s| s.round_ties_even() as i64).collect();
    let sum: i64 = out.iter().sum();
    if let Some(last) = out.last_mut() {
        *last += total - sum;
    }
    out
}

/// A table's rows in whole EMU for a frame `height` EMU tall: grown in proportion to
/// fill it when they are shorter, summing to it exactly; rows taller than the frame are
/// kept as they are, since a row never shrinks below its words, and the difference is
/// the table's overflow.
pub(super) fn table_rows(rows: &[f64], height: i64) -> Vec<i64> {
    let sum: f64 = rows.iter().sum();
    let frame = height as f64;
    if sum <= 0.0 {
        return rows.iter().map(|r| r.round_ties_even() as i64).collect();
    }
    if sum <= frame {
        let grown: Vec<f64> = rows.iter().map(|r| r * frame / sum).collect();
        return whole_emu(&grown, height);
    }
    rows.iter().map(|r| r.ceil() as i64).collect()
}

pub(super) fn point(x: i64, y: i64) -> Box<a::Point2D> {
    Box::new(a::Point2D {
        x: Some(Emu(x)),
        y: Some(Emu(y)),
        ..a::Point2D::default()
    })
}

pub(super) fn extent(cx: i64, cy: i64) -> Box<a::PositiveSize2D> {
    Box::new(a::PositiveSize2D {
        cx: Some(Emu(cx)),
        cy: Some(Emu(cy)),
        ..a::PositiveSize2D::default()
    })
}

/// Sets an `a:xfrm`'s offset and extent, keeping its rotation and flips.
pub(super) fn place(xfrm: &mut Option<Box<a::Transform2D>>, frame: Frame) {
    let x = xfrm.get_or_insert_with(Box::default);
    x.off = Some(point(frame.x, frame.y));
    x.ext = Some(extent(frame.cx, frame.cy));
}

/// Writes a part's frames and autofit settings into the deck.
pub(super) fn apply(
    deck: &mut Deck,
    part: PartRef,
    writes: Vec<Write>,
) -> Result<(), LayoutFailure> {
    if writes.is_empty() {
        return Ok(());
    }
    let missing = |location: &[usize]| LayoutFailure::Missing {
        part,
        location: location.to_vec(),
    };
    let tree = tree_of_mut(deck, part).ok_or_else(|| missing(&[]))?;
    for write in writes {
        match write {
            Write::Element { location, frame } => {
                let entry = entry_at_mut(tree, &location).ok_or_else(|| missing(&location))?;
                match entry {
                    p::GroupShapeChoiceChoice::Sp(s) => {
                        place(&mut s.sp_pr.get_or_insert_with(Box::default).xfrm, frame)
                    }
                    p::GroupShapeChoiceChoice::Pic(s) => {
                        place(&mut s.sp_pr.get_or_insert_with(Box::default).xfrm, frame)
                    }
                    p::GroupShapeChoiceChoice::CxnSp(s) => {
                        place(&mut s.sp_pr.get_or_insert_with(Box::default).xfrm, frame)
                    }
                    p::GroupShapeChoiceChoice::GraphicFrame(s) => place(&mut s.xfrm, frame),
                    p::GroupShapeChoiceChoice::GrpSp(g) => {
                        let x = g
                            .grp_sp_pr
                            .get_or_insert_with(Box::default)
                            .xfrm
                            .get_or_insert_with(Box::default);
                        x.off = Some(point(frame.x, frame.y));
                        x.ext = Some(extent(frame.cx, frame.cy));
                    }
                    p::GroupShapeChoiceChoice::ContentPart(_)
                    | p::GroupShapeChoiceChoice::ContentPart14(_) => {
                        return Err(missing(&location));
                    }
                }
            }
            Write::Group { location, frame } => {
                let Some(p::GroupShapeChoiceChoice::GrpSp(g)) = entry_at_mut(tree, &location)
                else {
                    return Err(missing(&location));
                };
                // The children are written in slide coordinates, so the group's child
                // space is its own frame.
                let x = g
                    .grp_sp_pr
                    .get_or_insert_with(Box::default)
                    .xfrm
                    .get_or_insert_with(Box::default);
                x.off = Some(point(frame.x, frame.y));
                x.ext = Some(extent(frame.cx, frame.cy));
                x.ch_off = Some(point(frame.x, frame.y));
                x.ch_ext = Some(extent(frame.cx, frame.cy));
            }
            Write::Table {
                location,
                columns,
                rows,
            } => {
                let Some(p::GroupShapeChoiceChoice::GraphicFrame(frame)) =
                    entry_at_mut(tree, &location)
                else {
                    return Err(missing(&location));
                };
                let table = table_of_mut(frame).ok_or_else(|| missing(&location))?;
                if let Some(grid) = table.tbl_grid.as_deref_mut() {
                    for (col, w) in grid.grid_col.iter_mut().zip(&columns) {
                        col.w = Some(Emu(*w));
                    }
                }
                for (row, h) in table.tr.iter_mut().zip(&rows) {
                    row.h = Some(Emu(*h));
                }
            }
            Write::Transform { location, xfrm } => {
                let Some(p::GroupShapeChoiceChoice::Sp(s)) = entry_at_mut(tree, &location) else {
                    return Err(missing(&location));
                };
                s.sp_pr.get_or_insert_with(Box::default).xfrm = Some(Box::new(xfrm));
            }
            Write::Connector {
                location,
                xfrm,
                geometry,
            } => {
                let Some(p::GroupShapeChoiceChoice::CxnSp(c)) = entry_at_mut(tree, &location)
                else {
                    return Err(missing(&location));
                };
                let sp_pr = c.sp_pr.get_or_insert_with(Box::default);
                sp_pr.xfrm = Some(Box::new(xfrm));
                if let Some(geometry) = geometry {
                    sp_pr.choice = Some(geometry);
                }
            }
            Write::Sketch { location, geometry } => {
                let sp_pr = match entry_at_mut(tree, &location) {
                    Some(p::GroupShapeChoiceChoice::Sp(s)) => &mut s.sp_pr,
                    Some(p::GroupShapeChoiceChoice::Pic(s)) => &mut s.sp_pr,
                    _ => return Err(missing(&location)),
                };
                sp_pr.get_or_insert_with(Box::default).choice = Some(geometry);
            }
            Write::NormalFit { location, fit } => {
                let Some(p::GroupShapeChoiceChoice::Sp(s)) = entry_at_mut(tree, &location) else {
                    return Err(missing(&location));
                };
                // Full size and no reduction are the attributes' defaults and are not written.
                let font_scale = Some(Percent(i64::from(fit.font_scale)))
                    .filter(|p| p.0 != i64::from(FULL_SCALE));
                let ln_spc_reduction =
                    Some(Percent(i64::from(fit.ln_spc_reduction))).filter(|p| p.0 != 0);
                let body = s.tx_body.get_or_insert_with(Box::default);
                let body_pr = body.body_pr.get_or_insert_with(Box::default);
                match &mut body_pr.choice {
                    Some(a::TextBodyPropertiesChoiceChoice::NormAutofit(n)) => {
                        n.font_scale = font_scale;
                        n.ln_spc_reduction = ln_spc_reduction;
                    }
                    other => {
                        *other = Some(a::TextBodyPropertiesChoiceChoice::NormAutofit(Box::new(
                            a::TextNormalAutofit {
                                font_scale,
                                ln_spc_reduction,
                                ..a::TextNormalAutofit::default()
                            },
                        )));
                    }
                }
            }
        }
    }
    Ok(())
}
