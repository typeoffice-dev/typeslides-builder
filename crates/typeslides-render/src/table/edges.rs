//! A cell's six edges: the line each comes to, and each drawn as a stroked
//! segment in the table's own px (SlideGlance 1's `emit_border`).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, DisplayList, DrawError, EdgeMode, Group, Item, Path, PathBuilder, PathItem,
};
use typecore_model::resolve::SchemaColor;
use typecore_model::resolve::{Applied, DrawingDefaults, Source};
use typeslides_model::resolve::{AppliedCell, Edge, Scope};

use typecore_render::error::RenderError;
use typecore_render::fill::outline::stroke;
use typecore_render::fill::{Notes, Placement};
use typecore_render::geometry::Drawn;
use typecore_render::shape::{face::Align, face::Face};
use typecore_render::spec::{FillSpec, OutlineSpec, Paints};
use typecore_render::spec::{line::Compound, line::LineFill};

/// The lines a cell's edges are drawn with; `None` draws nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Edges {
    pub top: Option<OutlineSpec>,
    pub bottom: Option<OutlineSpec>,
    pub left: Option<OutlineSpec>,
    pub right: Option<OutlineSpec>,
    pub diagonal_down: Option<OutlineSpec>,
    pub diagonal_up: Option<OutlineSpec>,
}

/// The line PowerPoint draws on a cell edge nothing states: solid black,
/// 1 pt. Measured in PowerPoint 16.113 on a table naming no style, one
/// naming an unknown GUID, one naming none in a deck whose
/// `tableStyles.xml` `@def` names a style it defines, and one whose style
/// states only `insideH` and `insideV` (its frame is black). It stays black
/// when the theme's `dk1` is red, so it is not a theme colour. A style that
/// wants no line on an edge states `<a:ln><a:noFill/></a:ln>` there, as the
/// built-in "No Style, No Grid" does (SlideGlance 1's `unstated_edge`).
pub(crate) fn unstated_edge() -> OutlineSpec {
    OutlineSpec {
        width: 12_700.0 / typecore_render::units::EMU_PER_PX,
        fill: LineFill::Solid(black()),
        dash: typecore_render::spec::line::DashStyle::Solid,
        custom_dash: None,
        cap: None,
        join: None,
        miter_limit: None,
        compound: Compound::Single,
        inset: false,
        head: None,
        tail: None,
    }
}

fn black() -> ResolvedColor {
    ResolvedColor::opaque(Rgb::new(0, 0, 0))
}

/// The lines `applied`'s edges come to. A side nothing states takes the
/// unstated edge; a diagonal nothing states draws nothing.
pub(crate) fn edges(
    paints: &Paints<'_>,
    scope: &Scope<'_>,
    applied: &AppliedCell<'_>,
) -> Result<Edges, RenderError> {
    let side = |e: &Option<Applied<'_, Edge<'_>>>| -> Result<Option<OutlineSpec>, RenderError> {
        match e
            .as_ref()
            .map(|e| edge(paints, scope, e.value))
            .transpose()?
            .flatten()
        {
            Some(stated) => Ok(stated),
            None => Ok(Some(unstated_edge())),
        }
    };
    let diagonal = |e: &Option<Applied<'_, Edge<'_>>>| -> Result<Option<OutlineSpec>, RenderError> {
        Ok(e.as_ref()
            .map(|e| edge(paints, scope, e.value))
            .transpose()?
            .flatten()
            .flatten())
    };
    Ok(Edges {
        top: side(&applied.top)?,
        bottom: side(&applied.bottom)?,
        left: side(&applied.left)?,
        right: side(&applied.right)?,
        diagonal_down: diagonal(&applied.diagonal_down)?,
        diagonal_up: diagonal(&applied.diagonal_up)?,
    })
}

/// The `lnL` and `lnR` a merge continuation states itself; a side it
/// leaves to the table style, or states nothing about, draws nothing.
pub(crate) fn own_sides(
    paints: &Paints<'_>,
    scope: &Scope<'_>,
    applied: &AppliedCell<'_>,
) -> Result<(Option<OutlineSpec>, Option<OutlineSpec>), RenderError> {
    let own = |e: &Option<Applied<'_, Edge<'_>>>| -> Result<Option<OutlineSpec>, RenderError> {
        match e {
            Some(e) if e.source == Source::Own => Ok(edge(paints, scope, e.value)?.flatten()),
            _ => Ok(None),
        }
    };
    Ok((own(&applied.left)?, own(&applied.right)?))
}

/// The line an edge comes to; `Some(None)` for a line stated to draw
/// nothing, `None` for a theme reference to a line the theme does not hold,
/// which leaves the edge unstated.
///
/// A cell's own `a:lnL` that states no fill element at all is stroked in
/// opaque black, as PowerPoint draws it
/// (`SlideGlance/slideglance:testing/corpus/decks/probes/table-rtl.pptx`: its
/// `<a:lnT><a:noFill/></a:lnT>` edges draw nothing). A theme line with no
/// fill of its own takes the reference's colour (SlideGlance 1's
/// `build_cell_borders` and `themeable_line`).
fn edge(
    paints: &Paints<'_>,
    scope: &Scope<'_>,
    edge: Edge<'_>,
) -> Result<Option<Option<OutlineSpec>>, RenderError> {
    let Some(line) = scope.cell_edge(edge) else {
        return Ok(None);
    };
    // PowerPoint draws a rule as wide as it states, so one of width 0 is
    // none (`testing/powerpoint-probes/text-outline-width`).
    if line.width.as_ref().is_some_and(|w| w.value == 0) {
        return Ok(Some(None));
    }
    if line.fill.is_some() {
        return Ok(Some(paints.outline(&line)?));
    }
    let fill = match edge {
        Edge::Line(_) => LineFill::Solid(black()),
        Edge::Reference(r) => match r.choice.as_ref() {
            Some(color) => LineFill::Solid(paints.palette.resolve(SchemaColor::from(color))?),
            None => return Ok(Some(None)),
        },
    };
    Ok(Some(Some(Paints::painted(&line, fill))))
}

/// The segment from `(x1, y1)` to `(x2, y2)` stroked with `outline`. A
/// compound line or one with arrowheads is drawn in the segment's own box,
/// where the mask splitting it is laid out, as SlideGlance 1 did (Light
/// Style 2's total row rule is a `dbl` line, drawn by PowerPoint as two).
pub(crate) fn segment(
    outline: &OutlineSpec,
    (x1, y1): (f64, f64),
    (x2, y2): (f64, f64),
    stroke_scale: f64,
    defaults: &DrawingDefaults,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    // A segment encloses nothing for an inset line to lie inside of: it is
    // stroked about its middle, as SlideGlance 1 stroked it.
    let centred;
    let outline = if outline.inset {
        centred = OutlineSpec {
            inset: false,
            ..outline.clone()
        };
        &centred
    } else {
        outline
    };
    let plain =
        outline.compound == Compound::Single && outline.head.is_none() && outline.tail.is_none();
    if plain {
        let path = line(x1, y1, x2, y2)?;
        // Where a patterned border's tiles start was not read: from the segment's origin.
        return Ok(stroke(outline, &path, stroke_scale, 1.0, None, defaults)?
            .map(|s| Item::Path(PathItem::stroked(path, s)))
            .into_iter()
            .collect());
    }
    let (left, top) = (x1.min(x2), y1.min(y2));
    let (w, h) = ((x2 - x1).abs(), (y2 - y1).abs());
    let path = line(x1 - left, y1 - top, x2 - left, y2 - top)?;
    let none = FillSpec::None;
    let face = Face {
        fill: &none,
        background: None,
        outline: Some(outline),
        placement: Placement {
            size: Some((w, h)),
            ..Placement::default()
        },
        stroke_scale,
        drawing_defaults: *defaults,
        crisp: false,
        // PowerPoint draws a table's rules anti-aliased, unlike a
        // rectangle's outline (`testing/powerpoint-probes/axis-edges`).
        outline_edges: EdgeMode::Smooth,
        align: Align::of(Some(outline)),
        clip: path.clone(),
        growth: &[],
        sampled_line: false,
    };
    let items = face.items(&Drawn::Single(path), list, notes)?;
    if items.is_empty() {
        return Ok(items);
    }
    let mut group = Group::new(items);
    group.transform = Affine::translate(left, top);
    Ok(vec![Item::Group(group)])
}

fn line(x1: f64, y1: f64, x2: f64, y2: f64) -> Result<Path, DrawError> {
    let mut b = PathBuilder::new();
    b.move_to(x1, y1).line_to(x2, y2);
    b.finish()
}
