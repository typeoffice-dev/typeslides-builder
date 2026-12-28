//! Where each cell of a table is drawn: the grid's columns, the rows grown
//! to their words (`typeslides_text::table`, the answer the layout writes),
//! and each cell's box in the table's own pixels, mirrored for a
//! right-to-left table.

use typecore_font::text_model::TextBody;
use typecore_model::schema::a;
use typeslides_model::resolve::Scope;
use typeslides_text::table::{CellEdit, TableGrid, is_hidden, span};

use crate::slide::Renderer;
use typecore_render::error::RenderError;
use typecore_render::text::{composed_body, measuring};
use typecore_render::units::EMU_PER_PX;

/// A table's columns and rows, in px.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Grid {
    pub columns: Vec<f64>,
    pub rows: Vec<f64>,
    /// The height the words of each `a:tc` ask for with its margins, row by row
    /// ([`typeslides_text::table::TableSize::needs`]); empty where no text is drawn.
    needs: Vec<Vec<f64>>,
}

/// One `a:tc` of a table, where it is drawn.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placed<'a> {
    pub cell: &'a a::TableCell,
    pub row: usize,
    /// The grid column it starts in: its place among the row's `a:tc`,
    /// merge continuations counted, which the table style is keyed by.
    pub column: usize,
    /// The cell's box in the table's own px: the columns and rows it spans
    /// for a cell that draws, its own column and row for a continuation.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Where its `lnL` and its `lnR` stand: the box's left and right, or
    /// its right and left in a right-to-left table, where a cell's reading
    /// starts at its right (`SlideGlance/slideglance:testing/corpus/decks/probes/table-rtl.pptx`:
    /// the table's right edge carries the first column's `lnL`).
    pub start_x: f64,
    pub end_x: f64,
    /// True for a cell a merge hides (`hMerge`, `vMerge`): the cell that
    /// starts the span draws its fill and words.
    pub hidden: bool,
}

impl Grid {
    /// The grid of `table`: its columns as the grid states them, its rows as
    /// they state them and grown to their words where text is drawn.
    pub(crate) fn of<'a>(
        r: &Renderer<'a>,
        scope: &Scope<'a>,
        table: &'a a::Table,
        key: &str,
    ) -> Result<Self, RenderError> {
        let px = |emu: f64| emu / EMU_PER_PX;
        let Some(state) = r.text.as_ref() else {
            let columns = table
                .tbl_grid
                .as_deref()
                .map(|g| {
                    g.grid_col
                        .iter()
                        .map(|c| px(c.w.map_or(0.0, |w| w.0 as f64)))
                        .collect()
                })
                .unwrap_or_default();
            let rows = table
                .tr
                .iter()
                .map(|row| px(row.h.map_or(0.0, |h| h.0 as f64)))
                .collect();
            return Ok(Self {
                columns,
                rows,
                needs: Vec::new(),
            });
        };
        // A cell whose words are drawn with edits not built yet is measured with them.
        let composed = r
            .composing
            .filter(|c| c.key == key)
            .and_then(|c| c.cell.map(|cell| (cell, c.edits)));
        let fields = &state.fields;
        let grid = match composed {
            Some(((row, column), edits)) => {
                let edit =
                    |body: &mut TextBody| composed_body(body, &mut Vec::new(), edits, fields);
                TableGrid::edited(
                    scope,
                    table,
                    Some(CellEdit {
                        row,
                        column,
                        edit: &edit,
                    }),
                )?
            }
            None => TableGrid::new(scope, table)?,
        };
        let size = measuring(state, &scope.theme(), |ctx| grid.measure(ctx, None));
        Ok(Self {
            columns: size.columns.into_iter().map(px).collect(),
            rows: size.rows.into_iter().map(px).collect(),
            needs: size
                .needs
                .into_iter()
                .map(|row| row.into_iter().map(px).collect())
                .collect(),
        })
    }

    pub(crate) fn width(&self) -> f64 {
        self.columns.iter().sum()
    }

    /// The height the words of the `a:tc` at `row` and `column` ask for with its margins.
    pub(crate) fn need(&self, row: usize, column: usize) -> f64 {
        let of_row = self.needs.get(row);
        of_row.and_then(|r| r.get(column)).copied().unwrap_or(0.0)
    }

    pub(crate) fn height(&self) -> f64 {
        self.rows.iter().sum()
    }

    /// Every `a:tc` of `table`, row by row, where it is drawn.
    ///
    /// The walk runs left to right whatever the table's direction; only
    /// where each cell is drawn moves. A `gridSpan` still covers one block
    /// of the same width, a continuation still advances one column, and
    /// the style's first and last columns still key off the walk's index,
    /// so `@rtl` needs no second rule (SlideGlance 1's `drawn_x`).
    pub(crate) fn cells<'a>(&self, table: &'a a::Table) -> Vec<Vec<Placed<'a>>> {
        let rtl = table.tbl_pr.as_deref().and_then(|p| p.rtl).unwrap_or(false);
        let table_width = self.width();
        let mut y = 0.0;
        let mut out = Vec::with_capacity(table.tr.len());
        for (row, tr) in table.tr.iter().enumerate() {
            let mut logical_x = 0.0;
            let mut cells = Vec::with_capacity(tr.tc.len());
            for (column, cell) in tr.tc.iter().enumerate() {
                let hidden = is_hidden(cell);
                let (w, h) = if hidden {
                    (
                        spanned(&self.columns, column, 1),
                        spanned(&self.rows, row, 1),
                    )
                } else {
                    (
                        spanned(&self.columns, column, span(cell.grid_span)),
                        spanned(&self.rows, row, span(cell.row_span)),
                    )
                };
                let x = if rtl {
                    table_width - logical_x - w
                } else {
                    logical_x
                };
                let (start_x, end_x) = if rtl { (x + w, x) } else { (x, x + w) };
                cells.push(Placed {
                    cell,
                    row,
                    column,
                    x,
                    y,
                    w,
                    h,
                    start_x,
                    end_x,
                    hidden,
                });
                logical_x += self.columns.get(column).copied().unwrap_or(0.0);
            }
            out.push(cells);
            y += self.rows.get(row).copied().unwrap_or(0.0);
        }
        out
    }
}

/// The summed size of `count` entries of `sizes` from `start`, cut at the
/// end of the list.
fn spanned(sizes: &[f64], start: usize, count: usize) -> f64 {
    sizes.iter().skip(start).take(count).sum()
}
