//! A table measured by its rows' text: the answer the layout writes back into a graphic
//! frame and the renderer draws the rows at, so the two cannot come apart.
//!
//! The columns are the grid's (`a:tblGrid/a:gridCol/@w`); text never widens them. A
//! table measured at another width scales every column by the same factor. A row is as
//! tall as its stated height (`a:tr/@h`) or its tallest cell's words with the cell's top
//! and bottom margins, whichever is more. A cell over several columns (`gridSpan`) wraps
//! at their summed width; a cell a merge hides (`hMerge`, `vMerge`) asks for nothing. A
//! cell over several rows (`rowSpan`) asks those rows for its height together: where they
//! already hold it nothing changes, and where they fall short the last row it spans takes
//! the whole shortfall, the rows above keeping their own heights (PowerPoint, measured in
//! SlideGlance 1's `probes/table-rows.pptx`: rows of 80 and 40 px, 80 and 0, 40, 80 and 0,
//! and three of 0 under an eight-line span all grow only their last row).
//!
//! A cell turned by its `vert` (`vert`, `vert270`, `eaVert`, `mongolianVert`) asks for its
//! top and bottom margins and 2 pt, whatever its words: PowerPoint 16.113 keeps such a row at its
//! stated height or that, whichever is more, and lays the words down the row
//! (`testing/powerpoint-probes/table-vertical-cells`). A `wordArtVert` or `wordArtVertRtl`
//! cell asks for the same: PowerPoint 16.113.4 for Mac stacks its words in columns as tall
//! as the cell and never grows its row (`testing/powerpoint-probes/vrt-variants`,
//! `wordart-vert-cells`).
//!
//! The frame's height does not stretch the rows: PowerPoint 16.113 draws a table whose
//! frame is taller than its rows with each row at its own height and the rest of the
//! frame empty. A layout that sizes the frame to the rows writes the rows it chose.

use typecore_font::text_model::{
    BodyProperties, HorizontalOverflow, TextBody, TextVerticalType, VerticalAnchor, WrapMode,
};
use typecore_model::schema::a;
use typecore_units::Emu;
use typeslides_model::resolve::{CellPosition, Scope, table_style_of};

use crate::applied::cell_text_body;
use typecore_text::applied::{TextError, vertical_type};
use typecore_text::body::{MeasureConstraint, MeasureContext, TextRequest};

/// EMU in a pixel at 96 pixels to the inch.
const EMU_PER_PX: f64 = 9525.0;

/// What a turned cell asks for besides its top and bottom margins: 2 pt, in EMU.
const TURNED_CELL_ROOM: f64 = 25_400.0;

/// `a:tcPr`'s margins when it states none, in EMU.
const DEFAULT_MARGIN_X: i64 = 91_440;
const DEFAULT_MARGIN_Y: i64 = 45_720;

/// A table's grid and the words of each cell, ready to be measured at any width.
pub struct TableGrid {
    /// Column widths in EMU, as the grid states them.
    columns: Vec<f64>,
    rows: Vec<RowGrid>,
}

struct RowGrid {
    /// The stated height, in EMU.
    height: f64,
    cells: Vec<CellGrid>,
}

struct CellGrid {
    /// The first grid column the cell covers.
    column: usize,
    columns: usize,
    rows: usize,
    /// `None` for a cell a merge hides.
    request: Option<TextRequest>,
    /// Whether `a:tcPr@vert` turns the cell's words.
    turned: bool,
}

/// The words of one cell of a table changed before they are measured
/// ([`TableGrid::edited`]): the cell's row and grid column, and the change.
#[derive(Clone, Copy)]
pub struct CellEdit<'e> {
    pub row: usize,
    pub column: usize,
    pub edit: &'e dyn Fn(&mut TextBody),
}

/// A table's columns and rows, in EMU.
#[derive(Debug, Clone, PartialEq)]
pub struct TableSize {
    pub columns: Vec<f64>,
    pub rows: Vec<f64>,
}

impl TableSize {
    #[must_use]
    pub fn width(&self) -> f64 {
        self.columns.iter().sum()
    }

    #[must_use]
    pub fn height(&self) -> f64 {
        self.rows.iter().sum()
    }
}

/// How many grid columns or rows a span attribute covers: at least one.
#[must_use]
pub fn span(n: Option<i64>) -> usize {
    n.map_or(1, |n| usize::try_from(n.max(1)).unwrap_or(1))
}

/// Whether a merge hides `cell` (`hMerge` or `vMerge`): the cell that starts the span
/// draws and measures for it.
#[must_use]
pub fn is_hidden(cell: &a::TableCell) -> bool {
    cell.h_merge == Some(true) || cell.v_merge == Some(true)
}

impl TableGrid {
    /// Every cell's words through the cell text chain: its own text, the table style's
    /// text styles for the parts covering it, then the other style and the presentation's.
    ///
    /// # Errors
    ///
    /// [`TextError`] when a cell's words name something the deck does not hold.
    pub fn new<'a>(scope: &Scope<'a>, table: &'a a::Table) -> Result<Self, TextError> {
        Self::edited(scope, table, None)
    }

    /// [`TableGrid::new`], the words of one cell measured as `edit` changes them: the
    /// words a canvas draws there before they are built.
    ///
    /// # Errors
    ///
    /// [`TextError`] when a cell's words name something the deck does not hold.
    pub fn edited<'a>(
        scope: &Scope<'a>,
        table: &'a a::Table,
        edit: Option<CellEdit<'_>>,
    ) -> Result<Self, TextError> {
        let columns: Vec<f64> = table
            .tbl_grid
            .as_deref()
            .map(|g| {
                g.grid_col
                    .iter()
                    .map(|c| c.w.map_or(0.0, |w| w.0 as f64))
                    .collect()
            })
            .unwrap_or_default();
        let flags = table.tbl_pr.as_deref().cloned().unwrap_or_default();
        let style = table_style_of(scope.deck(), table);
        let empty_body = empty_cell_body();
        let row_count = table.tr.len();
        let mut rows = Vec::with_capacity(row_count);
        for (r, row) in table.tr.iter().enumerate() {
            let mut cells = Vec::with_capacity(row.tc.len());
            for (column, cell) in row.tc.iter().enumerate() {
                let request = if is_hidden(cell) {
                    None
                } else {
                    let at = CellPosition {
                        row: r,
                        column,
                        row_count,
                        column_count: columns.len(),
                    };
                    let applied = scope.table_cell(cell, style.as_deref(), &flags, at);
                    let body = cell.tx_body.as_deref().unwrap_or(&empty_body);
                    let mut text = cell_text_body(
                        scope,
                        body,
                        &applied.text_styles,
                        cell_body_properties(cell.tc_pr.as_deref()),
                    )?;
                    if let Some(edit) = &edit
                        && (edit.row, edit.column) == (r, column)
                    {
                        (edit.edit)(&mut text);
                    }
                    let mut request = TextRequest::of_body(&text);
                    request.is_table_cell = true;
                    Some(request)
                };
                cells.push(CellGrid {
                    column,
                    columns: span(cell.grid_span),
                    rows: span(cell.row_span),
                    request,
                    turned: is_turned(cell.tc_pr.as_deref()),
                });
            }
            rows.push(RowGrid {
                height: row.h.map_or(0.0, |h| h.0 as f64),
                cells,
            });
        }
        Ok(Self { columns, rows })
    }

    /// The grid's own width, in EMU.
    #[must_use]
    pub fn natural_width(&self) -> f64 {
        self.columns.iter().sum()
    }

    /// The columns at `width` (the grid's own where `None`) and the rows their words
    /// need at those columns.
    ///
    /// The context is the memo of the cells' heights: measured again through the same
    /// context (the layout keeps one a deck), a table lays out only the cells whose words
    /// or widths changed and takes every other cell's height from memory
    /// ([`MeasureContext::counts`]).
    pub fn measure(&self, ctx: &mut MeasureContext<'_>, width: Option<f64>) -> TableSize {
        let natural = self.natural_width();
        let columns: Vec<f64> = match width {
            Some(w) if natural > 0.0 => self.columns.iter().map(|c| c * w / natural).collect(),
            _ => self.columns.clone(),
        };
        let span_width = |from: usize, n: usize| -> f64 { columns.iter().skip(from).take(n).sum() };
        let mut rows: Vec<f64> = self.rows.iter().map(|r| r.height).collect();
        let mut spanning = Vec::new();
        for (r, row) in self.rows.iter().enumerate() {
            for cell in &row.cells {
                let Some(request) = &cell.request else {
                    continue;
                };
                let needed = if cell.turned {
                    let ins = request.insets;
                    (ins.top + ins.bottom) * EMU_PER_PX + TURNED_CELL_ROOM
                } else {
                    cell_height(ctx, request, span_width(cell.column, cell.columns))
                };
                if cell.rows > 1 {
                    spanning.push((r, cell.rows, needed));
                } else if needed > rows[r] {
                    rows[r] = needed;
                }
            }
        }
        for (r, n, needed) in spanning {
            let last = (r + n).min(rows.len());
            let have: f64 = rows[r..last].iter().sum();
            if needed > have
                && let Some(row) = rows[r..last].last_mut()
            {
                *row += needed - have;
            }
        }
        TableSize { columns, rows }
    }
}

/// The body a cell with no text body is measured and drawn as: PowerPoint's new cell,
/// one empty paragraph.
#[must_use]
pub fn empty_cell_body() -> a::TextBody {
    a::TextBody {
        p: vec![a::TextParagraph::default()],
        ..a::TextBody::default()
    }
}

/// Whether `a:tcPr@vert` stands a cell's words other than across it: turned a quarter,
/// or stacked (`wordArtVert`, `wordArtVertRtl`). Such a cell asks its row only for its
/// margins and [`TURNED_CELL_ROOM`].
fn is_turned(tc_pr: Option<&a::TableCellProperties>) -> bool {
    tc_pr
        .and_then(|t| t.vert.as_ref())
        .is_some_and(|v| !matches!(v, a::TextVerticalType::Horz))
}

/// The height, in EMU, a cell `width` EMU wide needs for its words and its margins.
fn cell_height(ctx: &mut MeasureContext<'_>, request: &TextRequest, width: f64) -> f64 {
    let ins = request.insets;
    let m = ctx.measure_text(
        request,
        MeasureConstraint {
            width: Some((width / EMU_PER_PX - ins.left - ins.right).max(0.0)),
            height: None,
        },
    );
    (m.height + ins.top + ins.bottom) * EMU_PER_PX
}

/// A cell's margins, anchor, direction and overflow from its `a:tcPr`; its words always
/// wrap. PowerPoint
/// 16.113 breaks a long line in a cell stating `wrap="none"` exactly where it breaks the
/// same line in one stating `square` or nothing (SlideGlance 1's `wrapping_in_cell`).
#[must_use]
pub fn cell_body_properties(tc_pr: Option<&a::TableCellProperties>) -> BodyProperties {
    let margin = |v: Option<i64>, default: i64| Emu(v.unwrap_or(default));
    let anchor = match tc_pr.and_then(|t| t.anchor.as_ref()) {
        Some(a::TextAnchoringType::Ctr) => VerticalAnchor::Ctr,
        Some(a::TextAnchoringType::B) => VerticalAnchor::B,
        _ => VerticalAnchor::T,
    };
    BodyProperties {
        anchor,
        margin_left: margin(tc_pr.and_then(|t| t.mar_l).map(|e| e.0), DEFAULT_MARGIN_X),
        margin_right: margin(tc_pr.and_then(|t| t.mar_r).map(|e| e.0), DEFAULT_MARGIN_X),
        margin_top: margin(tc_pr.and_then(|t| t.mar_t).map(|e| e.0), DEFAULT_MARGIN_Y),
        margin_bottom: margin(tc_pr.and_then(|t| t.mar_b).map(|e| e.0), DEFAULT_MARGIN_Y),
        wrap: WrapMode::Square,
        vert: tc_pr
            .and_then(|t| t.vert.as_ref())
            .map_or(TextVerticalType::Horz, vertical_type),
        anchor_center: tc_pr.and_then(|t| t.anchor_ctr).unwrap_or(false),
        horizontal_overflow: match tc_pr.and_then(|t| t.horz_overflow.as_ref()) {
            Some(a::TextHorzOverflowType::Clip) => HorizontalOverflow::Clip,
            _ => HorizontalOverflow::Overflow,
        },
        ..BodyProperties::default()
    }
}
