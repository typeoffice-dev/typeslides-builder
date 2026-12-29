//! One cell drawn: its fill (lit by its `a:cell3D`), its edges and its
//! words, in the order SlideGlance 1 drew them.

use typecore_draw::{EdgeMode, Group, Item, Path, Rect};
use typecore_model::resolve::SchemaColor;
use typecore_model::resolve::Source;
use typecore_text::drawn::frame::ShapeBox;
use typeslides_model::resolve::{AppliedCell, StyleOfTable};
use typeslides_text::applied::{cell_text_body, cell_text_paint};
use typeslides_text::table::cell_body_properties;

use super::edges::{edges, segment};
use super::grid::Placed;
use super::{at, rels_of};
use crate::slide::{Place, Renderer, SlidePart};
use typecore_render::error::RenderError;
use typecore_render::fill::{Notes, Placement};
use typecore_render::geometry::Drawn;
use typecore_render::shape::has_text;
use typecore_render::shape::{face::Align, face::Face};
use typecore_render::spec::{FillSpec, Paints};
use typecore_render::text::{BodyInput, body_items, composed_body};
use typecore_render::three_d::{self, Solid, Solids};

/// The table a cell lies in, as it is drawn.
#[derive(Clone, Copy)]
pub(super) struct Sheet<'c, 'a> {
    /// Where the table is drawn: its frame's map to the slide.
    pub place: &'c Place<'a>,
    /// True when the table lands axis-aligned on the slide.
    pub crisp: bool,
    /// The table's width and height in px.
    pub size: (f64, f64),
}

/// What one cell is drawn from.
pub(super) struct Cell<'c, 'a> {
    /// The key the table is drawn under.
    pub key: &'c str,
    pub part: &'c SlidePart<'a>,
    pub paints: &'c Paints<'c>,
    pub style: Option<&'c StyleOfTable<'c>>,
    pub placed: &'c Placed<'a>,
    pub applied: &'c AppliedCell<'c>,
    pub sheet: Sheet<'c, 'a>,
}

/// A cell's items, and its `lnR`, which is drawn after its row.
pub(super) struct DrawnCell {
    pub items: Vec<Item>,
    pub end_edge: Vec<Item>,
    /// Which of its sides have a line, as [`CellFrame::lined`] tells it.
    ///
    /// [`CellFrame::lined`]: typecore_render::boxes::edit::CellFrame::lined
    pub lined: [bool; 4],
}

impl<'a> Cell<'_, 'a> {
    pub(super) fn draw(
        &self,
        r: &mut Renderer<'a>,
        notes: &mut Notes,
    ) -> Result<DrawnCell, RenderError> {
        let (part, placed, applied) = (self.part, self.placed, self.applied);
        let (x, y, w, h) = (placed.x, placed.y, placed.w, placed.h);
        let stated = applied.fill.clone();
        let fill = match stated.and_then(|fill| part.scope.cell_fill(fill)) {
            Some(fill) => {
                let color = fill.value.placeholder_color.map(SchemaColor::from);
                self.paints
                    .found_in(rels_of(&part.scope, self.style, fill.source))
                    .fill(fill.value.value, color)?
            }
            None => FillSpec::None,
        };
        // A `a:cell3D` lights the cell's face: the bevel is drawn over the
        // rectangle and cut to it, before the edges, as a shape's bevel is
        // drawn over its face.
        let three_d = applied
            .cell_3d
            .as_ref()
            .map(|c| three_d::of_cell(c.value, c.source == Source::Own));
        let mut items = face(r, &fill, (x, y, w, h), self.sheet, three_d.as_ref(), notes)?;

        let edges = edges(self.paints, &part.scope, applied)?;
        let stroke_scale = self.sheet.place.stroke_scale;
        let mut stroke =
            |o: &Option<_>, from, to, out: &mut Vec<Item>| -> Result<(), RenderError> {
                if let Some(outline) = o {
                    out.extend(segment(
                        outline,
                        from,
                        to,
                        stroke_scale,
                        &r.drawing_defaults,
                        &mut r.list,
                        notes,
                    )?);
                }
                Ok(())
            };
        let mut end_edge = Vec::new();
        stroke(&edges.top, (x, y), (x + w, y), &mut items)?;
        stroke(&edges.bottom, (x, y + h), (x + w, y + h), &mut items)?;
        stroke(
            &edges.left,
            (placed.start_x, y),
            (placed.start_x, y + h),
            &mut items,
        )?;
        stroke(
            &edges.right,
            (placed.end_x, y),
            (placed.end_x, y + h),
            &mut end_edge,
        )?;
        stroke(&edges.diagonal_down, (x, y), (x + w, y + h), &mut items)?;
        stroke(&edges.diagonal_up, (x, y + h), (x + w, y), &mut items)?;

        items.extend(self.words(r, notes)?);
        let sides = [&edges.left, &edges.right, &edges.top, &edges.bottom];
        Ok(DrawnCell {
            items,
            end_edge,
            lined: sides.map(Option::is_some),
        })
    }

    /// The cell's words in its box, under the table style's text styles for
    /// the parts covering it; empty for a cell with none. A cell's words
    /// always wrap, and sit at the top where its anchor says nothing:
    /// PowerPoint 16.113 draws a one-line cell with no `anchor` in a row
    /// grown taller by its neighbour at the row's top.
    fn words(&self, r: &mut Renderer<'a>, notes: &mut Notes) -> Result<Vec<Item>, RenderError> {
        let (part, placed) = (self.part, self.placed);
        let cell = placed.cell;
        // A cell with no text draws nothing, yet takes a caret where its
        // geometry is recorded.
        let Some(xml) = cell.tx_body.as_deref().filter(|b| {
            has_text(Some(b))
                || r.records_text
                || r.composing_of(self.key, Some((placed.row, placed.column)))
                    .is_some()
        }) else {
            return Ok(Vec::new());
        };
        let styles = &self.applied.text_styles;
        let body = cell_text_body(
            &part.scope,
            xml,
            styles,
            cell_body_properties(cell.tc_pr.as_deref()),
        )?;
        let mut paints = cell_text_paint(&part.scope, xml, styles)?;
        let mut body = body;
        if let Some(edits) = r.composing_of(self.key, Some((placed.row, placed.column)))
            && let Some(state) = r.text.as_ref()
        {
            composed_body(&mut body, &mut paints, edits, &state.fields);
        }
        let table = self.sheet.place;
        let place = Place {
            to_page: table.to_page.then(at(placed.x, placed.y)),
            ancestors: table.ancestors.clone(),
            stroke_scale: table.stroke_scale,
            scene: None,
            grouped: table.grouped,
        };
        let drawn = body_items(
            r,
            &part.scope.theme(),
            BodyInput {
                body,
                paints: &paints,
                frame: ShapeBox {
                    width: placed.w,
                    height: placed.h,
                    rotation: 0.0,
                    flip_v: false,
                },
                place: &place,
                box_to_page: place.to_page,
                rels: part.rels,
                is_table_cell: true,
                ranges: None,
                recolour: None,
            },
            notes,
        )?;
        let Some(drawn) = drawn else {
            return Ok(Vec::new());
        };
        let transform = at(placed.x, placed.y).then(drawn.to_shape);
        if let Some(geometry) = drawn.geometry {
            r.record_text(
                self.key,
                Some((placed.row, placed.column)),
                transform,
                geometry,
                part.is_slide,
            );
        }
        Ok(drawn.item.map_or_else(Vec::new, |item| {
            let mut group = Group::new(vec![item]);
            group.transform = transform;
            vec![Item::Group(group)]
        }))
    }
}

/// A rectangle `(x, y, w, h)` of the table `sheet` filled with `fill`, lit by
/// `three_d` where it has one, drawn in its own space at its top left.
pub(super) fn face(
    r: &mut Renderer<'_>,
    fill: &FillSpec,
    (x, y, w, h): (f64, f64, f64, f64),
    sheet: Sheet<'_, '_>,
    three_d: Option<&three_d::ThreeD>,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let rect = Path::rect(Rect::new(0.0, 0.0, w, h))?;
    let face = Face {
        fill,
        background: None,
        outline: None,
        placement: Placement {
            size: Some((w, h)),
            rotation: 0.0,
            // A pattern in a cell lays its tiles on the slide's grid, as a
            // shape's does.
            to_page: Some(sheet.place.to_page.then(at(x, y))),
            // PowerPoint 16.114 ran the tiles of a picture on from the table's corner
            // across its cells, and stretched a picture over each cell
            // (`testing/powerpoint-probes/theme-overrides`, `table`).
            tiled_in: Some(Rect::new(-x, -y, sheet.size.0, sheet.size.1)),
        },
        stroke_scale: sheet.place.stroke_scale,
        drawing_defaults: r.drawing_defaults,
        crisp: sheet.crisp && three_d.is_none(),
        outline_edges: EdgeMode::Smooth,
        align: Align::Centre,
        clip: rect.clone(),
        growth: &[],
        sampled_line: false,
    };
    let drawn = Drawn::Single(rect);
    let items = match three_d {
        Some(scene) => {
            let body = Solid {
                outline: None,
                fill,
                line: None,
            };
            let mut solids = Solids {
                work: &mut r.solids,
                notes,
            };
            three_d::compose(scene, &face, &drawn, &body, &mut r.list, &mut solids)?
        }
        None => face.items(&drawn, &mut r.list, notes)?,
    };
    if items.is_empty() {
        return Ok(items);
    }
    let mut group = Group::new(items);
    group.transform = at(x, y);
    Ok(vec![Item::Group(group)])
}
