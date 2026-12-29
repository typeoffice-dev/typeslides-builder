//! `a:tbl` in a `p:graphicFrame`: the table style's background, then row by
//! row each cell's fill (lit by its `a:cell3D`), its edges and its words,
//! as one keyed group in the frame's box (SlideGlance 1's `table/render.rs`).
//!
//! A cell's own fill, edges and 3D format win over the table style's, part
//! by part as `typeslides_model::resolve::table` orders them. Each row's
//! `lnR` edges are drawn after the row's cells, so on the edge two cells
//! share the earlier cell's `lnR` lies over the next cell's `lnL`, as
//! PowerPoint shows it in either direction
//! (`SlideGlance/slideglance:testing/corpus/decks/probes/table-rtl.pptx`).

mod cell;
mod edges;
mod grid;
#[cfg(test)]
pub(crate) mod tests;

use std::rc::Rc;

use typecore_draw::{Affine, Group, Item, NodeKey, Rect};
use typecore_model::element::NonVisual;
use typecore_model::relationship::Relationship;
use typecore_model::resolve::{Effects, SchemaColor, Source};
use typecore_model::schema::a;
use typeslides_model::resolve::{CellPosition, Placed, Scope, StyleOfTable};
use typeslides_model::schema::p;
use typeslides_text::table::{cell_body_properties, span};

use crate::slide::walker::Walker;
use crate::slide::{Place, Renderer, SlidePart};
use cell::{Cell, Sheet};
use edges::segment;
use grid::Grid;
use typecore_render::boxes::edit::CellFrame;
use typecore_render::effects;
use typecore_render::error::RenderError;
use typecore_render::fill::Notes;
use typecore_render::spec::Paints;
use typecore_render::transform::Frame;

/// The table `frame` shows, if it shows one.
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

/// The relationships the pictures of a value from `source` are found through, for a table of
/// `scope`'s part in `style`: those of the part that holds the style for what the style states.
fn rels_of<'a>(
    scope: &Scope<'a>,
    style: Option<&StyleOfTable<'a>>,
    source: Source<'a>,
) -> &'a [Relationship] {
    match (source, style) {
        (Source::TableStyle, Some(style)) => style.rels,
        _ => scope.rels(source),
    }
}

/// The table `table` of the graphic frame `frame` of `part`, drawn; `None`
/// for a frame with no box, which draws nothing.
pub(crate) fn draw<'a>(
    r: &mut Renderer<'a>,
    walker: &Walker<'a>,
    part: &SlidePart<'a>,
    place: &Place<'a>,
    frame: &'a p::GraphicalObjectFrame,
    table: &'a a::Table,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let Some(xfrm) = part.scope.transform(Placed::Frame(frame)) else {
        return Ok(None);
    };
    let transform = Frame::of(xfrm.value).affine();
    let to_page = place.to_page.then(transform);
    let grid = Grid::of(r, &part.scope, table, key)?;
    let held = part.scope.table_style_of(table);
    let style = held.as_ref().map(|held| held.style.as_ref());
    let flags = table.tbl_pr.as_deref().cloned().unwrap_or_default();
    let palette = r.palette;
    let pictures = Rc::clone(&r.pictures);
    let paints = Paints {
        palette: &palette,
        rels: part.rels,
        resources: r.resources,
        linked: r.linked,
        pictures: &pictures,
    };
    // A table stating an effect container draws nothing at all: PowerPoint 16.114 for Mac
    // left the page blank for a table whose `a:tblPr` held an `a:effectDag`, and drew an
    // `a:effectLst`'s outer shadow behind the table (`testing/powerpoint-probes/not-drawn`,
    // `same-table-effects`). A table stating none takes its style's `a:tblBg` effects, the
    // same way: an `a:effect` list's shadow and the theme effect style an `a:effectRef`
    // names were drawn behind the table, an `a:effect` container left the page blank, and
    // the table's own list took the place of its style's
    // (`testing/powerpoint-probes/unprobed-rows`, `effects` slides 2 to 4 and 6).
    let effects = match flags.choice_2.as_ref() {
        Some(a::TablePropertiesChoice2Choice::EffectDag(_)) => return Ok(None),
        Some(a::TablePropertiesChoice2Choice::EffectLst(list)) => {
            effects::read(&paints, Effects::List(list), None)?
        }
        None => match style.and_then(|s| part.scope.table_background_effects(s)) {
            Some(t) if matches!(t.value.value, Effects::Container(_)) => return Ok(None),
            Some(t) => {
                let paints = paints.found_in(rels_of(&part.scope, held.as_ref(), t.source));
                effects::read(&paints, t.value.value, t.value.placeholder_color)?
            }
            None => None,
        },
    };
    let mut notes = Notes::new();
    let table_place = Place {
        to_page,
        ancestors: place.ancestors.clone(),
        stroke_scale: place.stroke_scale,
        scene: None,
        grouped: place.grouped,
    };
    // Cells meet each other and the table's edge, so an axis-aligned table
    // draws its fills with crisp edges: antialiased, a fractional zoom
    // blends each layer into the shared pixel and the slide shows through
    // as a 1 px seam.
    let crisp = to_page.is_axis_aligned();
    let mut items = Vec::new();

    // `a:tblBg` lies under every cell, so a part whose fill is partly
    // transparent is seen over it rather than over the slide. The table's own
    // `a:tblPr` fill takes its place: PowerPoint 16.114 for Mac drew it under
    // unfilled cells (`testing/powerpoint-probes/not-drawn`, `pattern`).
    let own = flags
        .choice
        .as_ref()
        .map(|c| paints.fill(c.into(), None))
        .transpose()?;
    let styled = style
        .and_then(|s| part.scope.table_background(s))
        .map(|bg| {
            let color = bg.value.placeholder_color.map(SchemaColor::from);
            paints
                .found_in(rels_of(&part.scope, held.as_ref(), bg.source))
                .fill(bg.value.value, color)
        })
        .transpose()?;
    let sheet = Sheet {
        place: &table_place,
        crisp,
        size: (grid.width(), grid.height()),
    };
    if let Some(fill) = own.or(styled) {
        let whole = (0.0, 0.0, grid.width(), grid.height());
        items.extend(cell::face(r, &fill, whole, sheet, None, &mut notes)?);
    }

    let rows = grid.cells(table);
    // Which sides of each cell drawn have a line, in the order the cells are drawn in.
    let mut lined = Vec::new();
    let (row_count, column_count) = (rows.len(), grid.columns.len());
    // A file can state a span past the end of its table: the cell reaches to that end.
    let spanned =
        |of: Option<i64>, at: usize, count: usize| span(of).min(count.saturating_sub(at)).max(1);
    let stroke_scale = place.stroke_scale;
    for row in &rows {
        let mut end_edges = Vec::new();
        for placed in row {
            let at = CellPosition {
                row: placed.row,
                column: placed.column,
                row_count,
                column_count,
            };
            let applied = part.scope.table_cell(placed.cell, style, &flags, at);
            if placed.hidden {
                // A continuation draws neither fill nor words: the cell
                // starting the span painted both. Under `vMerge` it draws
                // its own side edges, since the cell above may not reach
                // far enough by its own; under `hMerge` its top and bottom
                // are the starting cell's, which already span it, and a
                // second stroke over them would double the line.
                if placed.cell.v_merge == Some(true) {
                    let (left, right) = edges::own_sides(&paints, &part.scope, &applied)?;
                    let (y0, y1) = (placed.y, placed.y + placed.h);
                    if let Some(o) = &left {
                        items.extend(segment(
                            o,
                            (placed.start_x, y0),
                            (placed.start_x, y1),
                            stroke_scale,
                            &r.drawing_defaults,
                            &mut r.list,
                            &mut notes,
                        )?);
                    }
                    if let Some(o) = &right {
                        end_edges.extend(segment(
                            o,
                            (placed.end_x, y0),
                            (placed.end_x, y1),
                            stroke_scale,
                            &r.drawing_defaults,
                            &mut r.list,
                            &mut notes,
                        )?);
                    }
                }
                continue;
            }
            let drawn = Cell {
                key,
                part,
                paints: &paints,
                style: held.as_ref(),
                placed,
                applied: &applied,
                sheet,
            }
            .draw(r, &mut notes)?;
            items.extend(drawn.items);
            end_edges.extend(drawn.end_edge);
            lined.push(drawn.lined);
        }
        items.extend(end_edges);
    }
    walker.record_cells(r, key, || {
        rows.iter()
            .flatten()
            .filter(|c| !c.hidden)
            .zip(lined)
            .map(|(c, lined)| {
                let body = cell_body_properties(c.cell.tc_pr.as_deref());
                CellFrame {
                    row: c.row,
                    column: c.column,
                    rows: spanned(c.cell.row_span, c.row, row_count),
                    columns: spanned(c.cell.grid_span, c.column, column_count),
                    rect: Rect::new(c.x, c.y, c.w, c.h),
                    need: grid.need(c.row, c.column),
                    margin: body.margin_left.to_pixels(),
                    anchor: body.anchor,
                    lined,
                }
            })
            .collect()
    });
    let items = match &effects {
        Some(spec) => effects::apply(
            spec,
            items,
            &Frame::of(xfrm.value),
            Some(to_page),
            &mut r.list,
            &mut notes,
        )?,
        None => items,
    };
    r.notes(key, notes)?;

    let mut group = Group::new(items);
    group.transform = transform;
    group.key = Some(NodeKey::new(key)?);
    let named = frame
        .nv_graphic_frame_pr
        .as_deref()
        .and_then(|nv| nv.c_nv_pr.as_deref());
    r.link_group(&mut group, &NonVisual::of(named), part);
    Ok(Some(Item::Group(group)))
}

/// The map placing a cell's own space, its box's top left at the origin,
/// in the table's.
fn at(x: f64, y: f64) -> Affine {
    Affine::translate(x, y)
}
