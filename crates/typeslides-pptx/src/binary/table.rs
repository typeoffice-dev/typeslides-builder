//! The table a group of shapes makes up ([MS-ODRAW] 2.3.4.36): a shape for each cell, whose
//! edges give the grid, and a line for each border.

use std::cell::Cell;
use std::fmt::Write as _;
use std::ops::Range;

use typecore_package::limits::ReadLimits;

use super::body::{anchoring, text_body, text_flow};
use super::escher::prop;
use super::look::{fill_xml, line_xml};
use super::sheet::{EMU_PER_MASTER, Shape};
use super::unread::Left;
use super::xml::{Context, Rels};

/// The shape type of a line, which draws a border.
const LINE: u16 = 20;

/// What a group of shapes says of itself as a table (`tableProperties`).
const IS_TABLE: u32 = 1;
const RIGHT_TO_LEFT: u32 = 4;

/// Where the borders of a cell run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
    Top,
    Bottom,
    /// From the top left corner to the bottom right one.
    Down,
    /// From the bottom left corner to the top right one.
    Up,
}

impl Side {
    /// The element of a cell's properties that holds the border.
    fn tag(self) -> &'static str {
        match self {
            Side::Left => "a:lnL",
            Side::Right => "a:lnR",
            Side::Top => "a:lnT",
            Side::Bottom => "a:lnB",
            Side::Down => "a:lnTlToBr",
            Side::Up => "a:lnBlToTr",
        }
    }
}

pub(crate) const SIDES: [Side; 6] = [
    Side::Left,
    Side::Right,
    Side::Top,
    Side::Bottom,
    Side::Down,
    Side::Up,
];

/// One place of the grid.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place {
    /// The shape of the cell that covers it, by its index among the group's shapes.
    pub cell: u32,
    /// How many columns and rows the cell covers.
    pub span: (u32, u32),
    /// Whether the cell began in a column before this one, and in a row above.
    pub after_column: bool,
    pub after_row: bool,
    /// The line drawn along each of [`SIDES`], by its index among the group's shapes.
    pub borders: [Option<u32>; 6],
}

/// The grid of a table.
#[derive(Debug)]
pub(crate) struct Table {
    /// The widths of the columns and the heights of the rows, in the group's own units.
    pub columns: Vec<i64>,
    pub rows: Vec<i64>,
    /// The places, row by row.
    pub places: Vec<Place>,
    pub right_to_left: bool,
}

impl Table {
    /// Whether `group` says that it is a table.
    pub fn is(group: &Shape) -> bool {
        flags(group) & IS_TABLE != 0
    }

    /// The table `group` makes up, of at most `most` places, for one of `steps` at each place and
    /// at each place a line runs along. None when its shapes are no table: when cells overlap or
    /// leave a place of the grid empty, or when a shape is neither a cell nor a border.
    pub fn of(group: &Shape, most: usize, steps: &Cell<usize>) -> Option<Table> {
        let (borders, cells): (Vec<_>, Vec<_>) = group
            .children
            .iter()
            .enumerate()
            .partition(|(_, s)| s.shape_type == LINE);
        let edges = |from: usize| {
            let mut edges: Vec<i64> = cells
                .iter()
                .flat_map(|(_, s)| [s.rect[from], s.rect[from] + s.rect[from + 2]])
                .collect();
            edges.sort_unstable();
            edges.dedup();
            edges
        };
        let (x, y) = (edges(0), edges(1));
        let (columns, rows) = (x.len().checked_sub(1)?, y.len().checked_sub(1)?);
        let grid = columns.checked_mul(rows).filter(|grid| *grid <= most)?;
        // Cells that do not cover as many places as the grid has are no table, however many they
        // state by their edges: only a grid they may fill is made.
        let mut spans: Vec<(usize, Range<usize>, Range<usize>)> = Vec::with_capacity(cells.len());
        let mut covered = 0;
        for (cell, shape) in cells {
            let (from, to) = range(&x, shape.rect[0], shape.rect[2])?;
            let (top, bottom) = range(&y, shape.rect[1], shape.rect[3])?;
            if !shape.children.is_empty() || from == to || top == bottom {
                return None;
            }
            covered += (to - from) * (bottom - top);
            if covered > grid {
                return None;
            }
            spans.push((cell, from..to, top..bottom));
        }
        if grid == 0 || covered != grid {
            return None;
        }
        take(steps, grid)?;
        let mut places: Vec<Option<Place>> = vec![None; grid];
        for (cell, across, down) in spans {
            let span = (count(across.len())?, count(down.len())?);
            for row in down.clone() {
                for column in across.clone() {
                    let place = places.get_mut(row * columns + column)?;
                    // Two cells on one place end the reading, so no place is filled twice.
                    if place.is_some() {
                        return None;
                    }
                    *place = Some(Place {
                        cell: u32::try_from(cell).ok()?,
                        span,
                        after_column: column > across.start,
                        after_row: row > down.start,
                        borders: [None; 6],
                    });
                }
            }
        }
        let mut table = Table {
            places: places.into_iter().collect::<Option<_>>()?,
            columns: widths(&x),
            rows: widths(&y),
            right_to_left: flags(group) & RIGHT_TO_LEFT != 0,
        };
        for (index, line) in borders {
            table.border(u32::try_from(index).ok()?, line, (&x, &y), steps)?;
        }
        Some(table)
    }

    /// Puts the line `line` on the places it runs along, one of `steps` for each.
    fn border(
        &mut self,
        index: u32,
        line: &Shape,
        (x, y): (&[i64], &[i64]),
        steps: &Cell<usize>,
    ) -> Option<()> {
        let [left, top, width, height] = line.rect;
        let (from, to) = range(x, left, width)?;
        let (above, below) = range(y, top, height)?;
        let columns = self.columns.len();
        let mut put = |row: usize, column: usize, side: Side| {
            take(steps, 1)?;
            self.places.get_mut(row * columns + column)?.borders[side as usize] = Some(index);
            Some(())
        };
        if width == 0 {
            for row in above..below {
                if from > 0 {
                    put(row, from - 1, Side::Right)?;
                }
                if from < columns {
                    put(row, from, Side::Left)?;
                }
            }
        } else if height == 0 {
            for column in from..to {
                if above > 0 {
                    put(above - 1, column, Side::Bottom)?;
                }
                if above + 1 < y.len() {
                    put(above, column, Side::Top)?;
                }
            }
        } else {
            let side = if line.flip_h == line.flip_v {
                Side::Down
            } else {
                Side::Up
            };
            put(above, from, side)?;
        }
        Some(())
    }
}

impl Table {
    /// The line along each of [`SIDES`] of the cell that begins at the place `at`, by its index
    /// among the group's shapes: where a side runs along several places, that of the first one.
    fn lines(&self, at: usize) -> [Option<u32>; 6] {
        let (columns, rows) = self.places[at].span;
        let last_column = at + columns as usize - 1;
        let last_row = at + (rows as usize - 1) * self.columns.len();
        SIDES.map(|side| {
            let place = match side {
                Side::Right => last_column,
                Side::Bottom => last_row,
                Side::Left | Side::Top | Side::Down | Side::Up => at,
            };
            self.places[place].borders[side as usize]
        })
    }
}

/// The table's own flags of `group`.
fn flags(group: &Shape) -> u32 {
    group.props.get(prop::TABLE).unwrap_or(0)
}

/// `size`, measured in a space `own` long, where that space is drawn `drawn` long.
fn scaled(size: i64, drawn: i64, own: i64) -> i64 {
    if own == drawn || own == 0 {
        return size;
    }
    let scaled = i128::from(size) * i128::from(drawn) / i128::from(own);
    i64::try_from(scaled).unwrap_or(size)
}

/// Takes `count` of `steps`; none where fewer are left.
fn take(steps: &Cell<usize>, count: usize) -> Option<()> {
    steps.set(steps.get().checked_sub(count)?);
    Some(())
}

/// The indices of the edges `at` and `at + size` among `edges`.
fn range(edges: &[i64], at: i64, size: i64) -> Option<(usize, usize)> {
    let from = edges.binary_search(&at).ok()?;
    let to = edges.binary_search(&(at + size)).ok()?;
    (from <= to).then_some((from, to))
}

fn count(n: usize) -> Option<u32> {
    u32::try_from(n).ok()
}

fn widths(edges: &[i64]) -> Vec<i64> {
    edges.windows(2).map(|w| w[1] - w[0]).collect()
}

/// The height of a row, stated in units of the slide, in EMU: every row is rounded by itself, and
/// not at the edges it lies between, as a column is.
fn whole_units(height: i64) -> i64 {
    let units = (height as f64 / EMU_PER_MASTER).round();
    (units * EMU_PER_MASTER).round() as i64
}

/// The bytes the shortest cell takes, which bounds how many a part can hold.
const LEAST_CELL_BYTES: usize = 64;

/// The steps all the tables of a presentation may take together ([`Table::of`]). A cell takes over
/// two hundred bytes of the XML, for nine steps where two lines run along each of its sides, so no
/// tables that can be written run out of them. Groups that turn out to be none take theirs too.
pub(crate) fn steps(limits: &ReadLimits) -> usize {
    usize::try_from(limits.total_xml_bytes / 16).unwrap_or(usize::MAX)
}

/// The table `group` makes up as the graphic of a frame, with the height of its rows together; none
/// when its shapes are no table.
pub(crate) fn graphic(group: &Shape, cx: &Context<'_>, rels: &mut Rels) -> Option<(String, i64)> {
    if !Table::is(group) {
        return None;
    }
    let Some(table) = Table::of(group, cx.cap / LEAST_CELL_BYTES, cx.table_steps) else {
        cx.leave(Left::Table);
        return None;
    };
    let [_, _, width, height] = group.rect;
    let [_, _, own_width, own_height] = group.child_space.unwrap_or(group.rect);
    let mut out = format!(
        "<a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr{}/><a:tblGrid>",
        if table.right_to_left {
            " rtl=\"1\""
        } else {
            ""
        }
    );
    for column in &table.columns {
        let _ = write!(
            out,
            "<a:gridCol w=\"{}\"/>",
            scaled(*column, width, own_width)
        );
    }
    out.push_str("</a:tblGrid>");
    let mut together = 0i64;
    for (row, height_of_row) in table.rows.iter().enumerate() {
        let height_of_row = scaled(whole_units(*height_of_row), height, own_height);
        together = together.saturating_add(height_of_row);
        let _ = write!(out, "<a:tr h=\"{height_of_row}\">");
        let first = row * table.columns.len();
        for at in first..first + table.columns.len() {
            if cx.over(out.len()) {
                return Some((out, together));
            }
            cell(&mut out, group, &table, at, cx, rels);
        }
        out.push_str("</a:tr>");
    }
    out.push_str("</a:tbl></a:graphicData></a:graphic>");
    Some((out, together))
}

/// Writes the place `at` of `table`: the cell itself where it begins, and nothing but that it is
/// covered at the other places the cell takes, where PowerPoint reads neither a text nor a look.
fn cell(
    out: &mut String,
    group: &Shape,
    table: &Table,
    at: usize,
    cx: &Context<'_>,
    rels: &mut Rels,
) {
    let place = &table.places[at];
    let shape = &group.children[place.cell as usize];
    let (columns, rows) = place.span;
    out.push_str("<a:tc");
    // A place states how many rows its cell covers in the cell's first row, and how many columns in
    // its first column.
    if rows > 1 && !place.after_row {
        let _ = write!(out, " rowSpan=\"{rows}\"");
    }
    if columns > 1 && !place.after_column {
        let _ = write!(out, " gridSpan=\"{columns}\"");
    }
    if place.after_column {
        out.push_str(" hMerge=\"1\"");
    }
    if place.after_row {
        out.push_str(" vMerge=\"1\"");
    }
    out.push('>');
    let covered = place.after_column || place.after_row;
    match shape.text.as_ref().filter(|_| !covered) {
        Some(text) => out.push_str(&text_body(shape, text, None, cx, rels, true)),
        None => out.push_str(
            "<a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\"/></a:p></a:txBody>",
        ),
    }
    if covered {
        out.push_str("<a:tcPr/></a:tc>");
        return;
    }
    let margin = |id: u16, default: u32, name: &str| match shape.props.get(id) {
        Some(v) if v != default => format!(" {name}=\"{}\"", v as i32),
        _ => String::new(),
    };
    let _ = write!(
        out,
        "<a:tcPr{}{}{}{}{}{} horzOverflow=\"overflow\">",
        margin(prop::TEXT_LEFT, 91_440, "marL"),
        margin(prop::TEXT_RIGHT, 91_440, "marR"),
        margin(prop::TEXT_TOP, 45_720, "marT"),
        margin(prop::TEXT_BOTTOM, 45_720, "marB"),
        text_flow(&shape.props),
        anchoring(shape.props.get(prop::ANCHOR_TEXT)),
    );
    for (side, line) in SIDES.into_iter().zip(table.lines(at)) {
        match line {
            Some(border) => {
                let line = &group.children[border as usize];
                out.push_str(&line_xml(line, cx, true, side.tag()));
            }
            // A cell that states no border at a side has the border of a table without a style.
            None if !matches!(side, Side::Down | Side::Up) => {
                let _ = write!(out, "<{0}><a:noFill/></{0}>", side.tag());
            }
            None => {}
        }
    }
    out.push_str(&fill_xml(&shape.props, cx, rels, true));
    out.push_str("</a:tcPr></a:tc>");
}

#[cfg(test)]
mod tests;
