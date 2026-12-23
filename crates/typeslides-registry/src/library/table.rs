//! `DataTable`: a table of text cells by rows, merged ranges filled in, with row and
//! column ids as PowerPoint numbers a new table's.

use std::collections::BTreeMap;

use super::{Call, Expanded, deep_merge, js, node, num, obj, text, val};
use crate::convenience;
use typecore_registry::node::Prop;

/// PowerPoint's default table style, Medium Style 2 - Accent 1.
const MEDIUM_STYLE_2_ACCENT_1: &str = "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}";
const TABLE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";
const ROW_ID_URI: &str = "{0D108BD9-81ED-4DB2-BD59-A6C34878D82A}";
const COLUMN_ID_URI: &str = "{9D8B030D-6E8A-4147-A177-3AD203B41FA5}";

/// What a place of the grid holds: a cell, or a part of a cell that spans over it.
#[derive(Clone)]
pub(super) enum Grid {
    /// The cell the item numbered `item` of the row states.
    Cell { item: usize, spec: CellSpec },
    /// A place the cell at `origin` (row, column) spans over.
    Covered { origin: (usize, usize) },
}

/// A cell as its item of `rows` states it.
#[derive(Clone)]
pub(super) struct CellSpec {
    text: String,
    pub col_span: usize,
    pub row_span: usize,
    props: Option<BTreeMap<String, Prop>>,
    /// The cell's own properties its `fill` and `border` write (`a:tcPr`).
    look: BTreeMap<String, Prop>,
}

impl CellSpec {
    /// The spec of a cell of one place that states `text` alone.
    pub(super) fn plain(text: String) -> CellSpec {
        CellSpec {
            text,
            col_span: 1,
            row_span: 1,
            props: None,
            look: BTreeMap::new(),
        }
    }

    /// The spec the item `cell` of a row states: a cell's text alone, or an object with it.
    pub(super) fn of(cell: &Prop) -> Result<CellSpec, String> {
        let spec = match cell {
            Prop::Object(spec) => spec,
            Prop::Null => return Ok(CellSpec::plain(String::new())),
            other => return Ok(CellSpec::plain(js::string(other))),
        };
        let look = cell_look(spec)?;
        let props = match spec.get("props") {
            None | Some(Prop::Null) => None,
            Some(Prop::Object(p)) => Some(p.clone()),
            Some(_) => return Err("a cell's props is an object of schema props".into()),
        };
        let text = match spec.get("text") {
            None | Some(Prop::Null) => String::new(),
            Some(t) => js::string(t),
        };
        Ok(CellSpec {
            text,
            col_span: span(spec, "colSpan")?,
            row_span: span(spec, "rowSpan")?,
            props,
            look,
        })
    }

    /// The table cell (`a:tc`) the spec writes, before what `cells` gives it is merged.
    pub(super) fn cell(self) -> BTreeMap<String, Prop> {
        let mut out = BTreeMap::new();
        if self.col_span > 1 {
            out.insert("gridSpan".to_string(), num(self.col_span as f64));
        }
        if self.row_span > 1 {
            out.insert("rowSpan".to_string(), num(self.row_span as f64));
        }
        out.insert("txBody".to_string(), body(&self.text));
        out.insert(
            "tcPr".to_string(),
            if self.look.is_empty() {
                Prop::Bool(true)
            } else {
                Prop::Object(self.look)
            },
        );
        match self.props {
            Some(p) => deep_merge(out, p),
            None => out,
        }
    }
}

/// The table cell a place at (`row`, `column`) writes that the cell at `origin` spans over,
/// before what `cells` gives it is merged.
pub(super) fn covered_cell(
    origin: (usize, usize),
    row: usize,
    column: usize,
) -> BTreeMap<String, Prop> {
    let mut out = BTreeMap::new();
    if column > origin.1 {
        out.insert("hMerge".to_string(), Prop::Bool(true));
    }
    if row > origin.0 {
        out.insert("vMerge".to_string(), Prop::Bool(true));
    }
    out.insert("txBody".to_string(), body(""));
    out.insert("tcPr".to_string(), Prop::Bool(true));
    out
}

/// The end mark a cell with no text writes.
pub(super) fn end_mark() -> Prop {
    obj([("lang", text("ko-KR"))])
}

/// The text body of a cell that holds the text `t` as one run.
fn body(t: &str) -> Prop {
    let p = if t.is_empty() {
        obj([("endParaRPr", end_mark())])
    } else {
        obj([("r", obj([("t", text(t))]))])
    };
    obj([
        ("bodyPr", Prop::Bool(true)),
        ("lstStyle", Prop::Bool(true)),
        ("p", p),
    ])
}

/// The cell properties a cell spec's `fill` and `border` write: the fill as the cell's fill
/// variant, the border as each of its four edges (`lnL`, `lnR`, `lnT`, `lnB`).
fn cell_look(spec: &BTreeMap<String, Prop>) -> Result<BTreeMap<String, Prop>, String> {
    let mut out = BTreeMap::new();
    if let Some(fill) = spec.get("fill").filter(|f| **f != Prop::Null) {
        let (variant, value) = convenience::fill(fill).map_err(|p| p.message().to_string())?;
        out.insert(variant, value);
    }
    if let Some(border) = spec.get("border").filter(|b| **b != Prop::Null) {
        let line = convenience::line(border).map_err(|p| p.message().to_string())?;
        for edge in EDGES {
            out.insert(edge.to_string(), line.clone());
        }
    }
    Ok(out)
}

/// A cell's four edges, which `border` writes alike.
pub(super) const EDGES: [&str; 4] = ["lnL", "lnR", "lnT", "lnB"];

fn span(spec: &BTreeMap<String, Prop>, name: &str) -> Result<usize, String> {
    match spec.get(name) {
        None | Some(Prop::Null) => Ok(1),
        Some(Prop::Number(n)) if *n >= 1.0 && n.fract() == 0.0 => Ok(*n as usize),
        Some(_) => Err(format!("a cell's {name} is a whole number from 1")),
    }
}

/// The grid `rows` fill over `width` columns: each item at the first place of its row no
/// cell above spans over.
///
/// # Errors
///
/// A row that is no list of cells, a cell that spans past the table or over another one, and
/// a row whose cells leave a column empty.
pub(super) fn grid(rows: &[Prop], width: usize) -> Result<Vec<Vec<Grid>>, String> {
    let height = rows.len();
    let mut grid: Vec<Vec<Option<Grid>>> = vec![vec![None; width]; height];
    for (r, row) in rows.iter().enumerate() {
        let Prop::List(cells) = row else {
            return Err(format!("row {} is a list of cells", r + 1));
        };
        let mut c = 0;
        for (item, cell) in cells.iter().enumerate() {
            while c < width && grid[r][c].is_some() {
                c += 1;
            }
            if c >= width {
                return Err(format!(
                    "row {} has more cells than the table has columns",
                    r + 1
                ));
            }
            let spec = CellSpec::of(cell)?;
            let (col_span, row_span) = (spec.col_span, spec.row_span);
            if c.checked_add(col_span).is_none_or(|end| end > width)
                || r.checked_add(row_span).is_none_or(|end| end > height)
            {
                return Err(format!(
                    "the cell at row {}, column {} spans past the table",
                    r + 1,
                    c + 1
                ));
            }
            for (dr, dc) in (0..row_span).flat_map(|dr| (0..col_span).map(move |dc| (dr, dc))) {
                let place = &mut grid[r + dr][c + dc];
                if place.is_some() {
                    return Err(format!(
                        "the cell at row {}, column {} overlaps another",
                        r + 1,
                        c + 1
                    ));
                }
                *place = Some(match (dr, dc) {
                    (0, 0) => Grid::Cell {
                        item,
                        spec: spec.clone(),
                    },
                    _ => Grid::Covered { origin: (r, c) },
                });
            }
            c += col_span;
        }
    }
    grid.into_iter()
        .enumerate()
        .map(|(r, row)| {
            row.into_iter()
                .enumerate()
                .map(|(c, place)| {
                    place.ok_or_else(|| format!("row {} leaves column {} empty", r + 1, c + 1))
                })
                .collect()
        })
        .collect()
}

/// The residue `cells` gives each row (`r2`) and cell (`r2c3`), by zero-based position.
type CellResidue = BTreeMap<(usize, Option<usize>), BTreeMap<String, Prop>>;

fn cell_residue(value: Option<Prop>) -> Result<CellResidue, String> {
    let mut out = BTreeMap::new();
    let Some(value) = value else {
        return Ok(out);
    };
    let Prop::Object(entries) = value else {
        return Err("cells is { r<row>c<column>: props, r<row>: props }".into());
    };
    for (key, props) in entries {
        let bad = || format!("cells key {key} is not r<row> or r<row>c<column>, counted from 1");
        let rest = key.strip_prefix('r').ok_or_else(bad)?;
        let (row, column) = match rest.split_once('c') {
            Some((r, c)) => (r, Some(c)),
            None => (rest, None),
        };
        let index = |s: &str| -> Result<usize, String> {
            match s.parse::<usize>() {
                Ok(n) if n >= 1 => Ok(n - 1),
                _ => Err(bad()),
            }
        };
        let at = (index(row)?, column.map(index).transpose()?);
        let Prop::Object(props) = props else {
            return Err(format!("cells.{key} is an object of schema props"));
        };
        out.insert(at, props);
    }
    Ok(out)
}

/// A table of `rows` at `frame`: each cell is text, `{ text, colSpan, rowSpan }` for a
/// merged cell, or `{ text, props }` with the cell's own schema props; `columns` gives
/// the column widths, every row is `rowHeight` tall unless `rowHeights` says otherwise,
/// and `cells` gives rows and cells schema props by position.
pub(super) fn data_table(mut call: Call<'_>) -> Expanded {
    let rows = match call.take("rows") {
        Some(Prop::List(r)) if !r.is_empty() => r,
        _ => return Err("a DataTable has rows and columns".into()),
    };
    let columns = match call.take("columns") {
        Some(Prop::List(c)) if !c.is_empty() => c,
        _ => return Err("a DataTable has rows and columns".into()),
    };
    let row_height = call.take("rowHeight").unwrap_or_else(|| text("1cm"));
    let row_heights = match call.take("rowHeights") {
        None => None,
        Some(Prop::List(h)) if h.len() == rows.len() => Some(h),
        Some(_) => return Err("rowHeights gives one height per row".into()),
    };
    let header = call.take("header").unwrap_or(Prop::Bool(true));
    let banded = call.take("banded").unwrap_or(Prop::Bool(true));
    let style = call
        .take("style")
        .unwrap_or_else(|| text(MEDIUM_STYLE_2_ACCENT_1));
    let frame = call.take("frame");
    let name = call.take("name").filter(js::truthy);
    let descr = call.take("descr").filter(js::truthy);
    let residue = cell_residue(call.take("cells"))?;

    let width = columns.len();
    let height = rows.len();
    let grid = grid(&rows, width)?;
    for at in residue.keys() {
        if at.0 >= height || at.1.is_some_and(|c| c >= width) {
            return Err(format!(
                "cells names row {}{}, outside the table",
                at.0 + 1,
                at.1.map(|c| format!(", column {}", c + 1))
                    .unwrap_or_default()
            ));
        }
    }

    let mut tr = Vec::new();
    for (r, cells) in grid.into_iter().enumerate() {
        let mut tc = Vec::new();
        for (c, place) in cells.into_iter().enumerate() {
            let mut out = match place {
                Grid::Cell { spec, .. } => spec.cell(),
                Grid::Covered { origin } => covered_cell(origin, r, c),
            };
            if let Some(p) = residue.get(&(r, Some(c))) {
                out = deep_merge(out, p.clone());
            }
            tc.push(Prop::Object(out));
        }
        let h = match &row_heights {
            Some(h) => h[r].clone(),
            None => row_height.clone(),
        };
        let mut row = BTreeMap::from([
            ("h".to_string(), h),
            (
                "extLst".to_string(),
                obj([(
                    "ext",
                    obj([
                        ("uri", text(ROW_ID_URI)),
                        ("rowId", val(num(10_000.0 + r as f64))),
                    ]),
                )]),
            ),
            ("tc".to_string(), Prop::List(tc)),
        ]);
        if let Some(p) = residue.get(&(r, None)) {
            row = deep_merge(row, p.clone());
        }
        tr.push(Prop::Object(row));
    }
    let grid_cols = columns
        .into_iter()
        .enumerate()
        .map(|(c, w)| {
            obj([
                ("w", w),
                (
                    "extLst",
                    obj([(
                        "ext",
                        obj([
                            ("uri", text(COLUMN_ID_URI)),
                            ("colId", val(num(20_000.0 + c as f64))),
                        ]),
                    )]),
                ),
            ])
        })
        .collect();
    let tbl = obj([
        (
            "tblPr",
            obj([
                ("firstRow", header),
                ("bandRow", banded),
                ("tableStyleId", style),
            ]),
        ),
        ("tblGrid", obj([("gridCol", Prop::List(grid_cols))])),
        ("tr", Prop::List(tr)),
    ]);
    let mut props = BTreeMap::new();
    if let Some(f) = frame {
        props.insert("frame".to_string(), f);
    }
    if let Some(n) = name {
        props.insert("name".to_string(), n);
    }
    if let Some(d) = descr {
        props.insert("descr".to_string(), d);
    }
    props.insert(
        "nvGraphicFramePr".to_string(),
        obj([(
            "cNvGraphicFramePr",
            obj([("graphicFrameLocks", obj([("noGrp", Prop::Bool(true))]))]),
        )]),
    );
    props.insert(
        "graphic".to_string(),
        obj([("graphicData", obj([("uri", text(TABLE_URI)), ("tbl", tbl)]))]),
    );
    Ok(node("GraphicFrame", props, Vec::new()))
}
