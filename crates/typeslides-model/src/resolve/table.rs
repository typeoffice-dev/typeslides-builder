//! A table cell against its table style: which parts cover it, in the order PowerPoint
//! applies them, and what its fill, edges and text styles come to.
//!
//! Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/table-style-parts`):
//! a part later in this order wins where two cover one cell: the whole table, the row
//! bands, the column bands, the last column, the first column, the last row, the first
//! row, then the corner cells. A header or footer row or column is taken out of the
//! banding only when its flag is on and the style has that part: with the flag on and
//! no `firstRow` part, the bands start at the first row.

use std::borrow::Cow;

use super::{Applied, Scope, Source};
use crate::table_styles::{builtin, normalize_guid};
use typecore_model::relationship::Relationship;
use typecore_model::resolve::{AppliedLine, Effects, Fill, Themed};
use typecore_model::schema::a;

/// Where a cell sits in its table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellPosition {
    pub row: usize,
    pub column: usize,
    pub row_count: usize,
    pub column_count: usize,
}

/// One part of a table style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    WholeTable,
    Band1H,
    Band2H,
    Band1V,
    Band2V,
    LastColumn,
    FirstColumn,
    LastRow,
    FirstRow,
    SouthEast,
    SouthWest,
    NorthEast,
    NorthWest,
}

impl Region {
    /// How far the part reaches, which decides where its outer edges fall.
    fn extent(self) -> Extent {
        match self {
            Region::WholeTable => Extent::Table,
            Region::Band1H | Region::Band2H | Region::LastRow | Region::FirstRow => Extent::Row,
            Region::Band1V | Region::Band2V | Region::LastColumn | Region::FirstColumn => {
                Extent::Column
            }
            Region::SouthEast | Region::SouthWest | Region::NorthEast | Region::NorthWest => {
                Extent::Cell
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Extent {
    Table,
    Row,
    Column,
    Cell,
}

/// The table style a table names: the deck's own under that ID, else the built-in one.
pub fn table_style<'a>(
    styles: Option<&'a a::TableStyleList>,
    id: Option<&str>,
) -> Option<Cow<'a, a::TableStyle>> {
    let wanted = normalize_guid(id?);
    styles
        .and_then(|list| {
            list.tbl_style
                .iter()
                .find(|s| s.style_id.as_deref().map(normalize_guid).as_deref() == Some(&wanted))
        })
        .map(Cow::Borrowed)
        .or_else(|| builtin(&wanted).map(Cow::Owned))
}

/// The style of a table.
#[derive(Debug, Clone)]
pub struct StyleOfTable<'a> {
    pub style: Cow<'a, a::TableStyle>,
    /// The relationships of the part that holds the style, where the pictures of its fills
    /// ([`Source::TableStyle`]) are looked up.
    pub rels: &'a [Relationship],
}

/// The parts of `style` that cover a cell at `at` under the table's flags, least
/// specific first.
pub fn regions<'s>(
    style: &'s a::TableStyle,
    flags: &a::TableProperties,
    at: CellPosition,
) -> Vec<(Region, &'s a::TablePartStyle)> {
    let on = |f: Option<bool>| f.unwrap_or(false);
    let part = |p: &'s Option<Box<a::TablePartStyle>>| p.as_deref();
    // A flag takes its row or column only where the style has the part.
    let first_row = on(flags.first_row) && at.row == 0 && style.first_row.is_some();
    let last_row = on(flags.last_row) && at.row + 1 == at.row_count && style.last_row.is_some();
    let first_col = on(flags.first_col) && at.column == 0 && style.first_col.is_some();
    let last_col =
        on(flags.last_col) && at.column + 1 == at.column_count && style.last_col.is_some();
    let header_row = on(flags.first_row) && style.first_row.is_some();
    let footer_row = on(flags.last_row) && style.last_row.is_some();
    let header_col = on(flags.first_col) && style.first_col.is_some();
    let footer_col = on(flags.last_col) && style.last_col.is_some();

    let mut out = Vec::new();
    let mut push = |region: Region, p: Option<&'s a::TablePartStyle>| {
        if let Some(p) = p {
            out.push((region, p));
        }
    };
    push(Region::WholeTable, part(&style.whole_tbl));
    if on(flags.band_row)
        && let Some(i) = band_index(at.row, header_row, at.row_count, footer_row)
    {
        if i % 2 == 0 {
            push(Region::Band1H, part(&style.band1_h));
        } else {
            push(Region::Band2H, part(&style.band2_h));
        }
    }
    if on(flags.band_col)
        && let Some(i) = band_index(at.column, header_col, at.column_count, footer_col)
    {
        if i % 2 == 0 {
            push(Region::Band1V, part(&style.band1_v));
        } else {
            push(Region::Band2V, part(&style.band2_v));
        }
    }
    if last_col {
        push(Region::LastColumn, part(&style.last_col));
    }
    if first_col {
        push(Region::FirstColumn, part(&style.first_col));
    }
    if last_row {
        push(Region::LastRow, part(&style.last_row));
    }
    if first_row {
        push(Region::FirstRow, part(&style.first_row));
    }
    let last_row_flag = on(flags.last_row) && at.row + 1 == at.row_count;
    let first_row_flag = on(flags.first_row) && at.row == 0;
    let last_col_flag = on(flags.last_col) && at.column + 1 == at.column_count;
    let first_col_flag = on(flags.first_col) && at.column == 0;
    if last_row_flag && last_col_flag {
        push(Region::SouthEast, part(&style.se_cell));
    }
    if last_row_flag && first_col_flag {
        push(Region::SouthWest, part(&style.sw_cell));
    }
    if first_row_flag && last_col_flag {
        push(Region::NorthEast, part(&style.ne_cell));
    }
    if first_row_flag && first_col_flag {
        push(Region::NorthWest, part(&style.nw_cell));
    }
    out
}

/// Which band a row or a column falls in, counting from the first one a header part
/// does not take; `None` where a header or footer part takes it.
fn band_index(index: usize, header: bool, count: usize, footer: bool) -> Option<usize> {
    if header && index == 0 {
        return None;
    }
    if footer && count > 0 && index + 1 == count {
        return None;
    }
    index.checked_sub(usize::from(header))
}

/// A cell edge: a line the cell or a part states, or a theme line through `a:lnRef`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edge<'a> {
    Line(&'a a::LineProperties),
    Reference(&'a a::StyleMatrixReference),
}

/// What a cell comes to: its fill, its six edges, its 3D format, and the text styles of
/// the parts covering it, most specific first (for `Scope::cell_text`).
#[derive(Debug, Clone, PartialEq)]
pub struct AppliedCell<'a> {
    pub fill: Option<Applied<'a, CellFill<'a>>>,
    pub left: Option<Applied<'a, Edge<'a>>>,
    pub right: Option<Applied<'a, Edge<'a>>>,
    pub top: Option<Applied<'a, Edge<'a>>>,
    pub bottom: Option<Applied<'a, Edge<'a>>>,
    pub diagonal_down: Option<Applied<'a, Edge<'a>>>,
    pub diagonal_up: Option<Applied<'a, Edge<'a>>>,
    /// `a:cell3D`: the cell's own, else the most specific part's.
    pub cell_3d: Option<Applied<'a, &'a a::Cell3D>>,
    pub text_styles: Vec<&'a a::TableStyleTextStyle>,
}

/// A cell's fill: stated, or a theme fill through `a:fillRef`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CellFill<'a> {
    Fill(Fill<'a>),
    Reference(&'a a::StyleMatrixReference),
}

fn edge(l: &a::ThemeableLineStyle) -> Option<Edge<'_>> {
    match l.choice.as_ref()? {
        a::ThemeableLineStyleChoiceChoice::Ln(ln) => Some(Edge::Line(ln)),
        a::ThemeableLineStyleChoiceChoice::LnRef(r) => Some(Edge::Reference(r)),
    }
}

impl<'a> Scope<'a> {
    /// The table style `table`, which stands on this scope's part, names: the style its
    /// `a:tblPr` holds, else the one its `a:tableStyleId` names in the deck's
    /// `ppt/tableStyles.xml` or among the built-in styles, which hold no picture.
    pub fn table_style_of(&self, table: &'a a::Table) -> Option<StyleOfTable<'a>> {
        match table.tbl_pr.as_deref()?.choice_3.as_ref()? {
            a::TablePropertiesChoice3Choice::TableStyle(style) => Some(StyleOfTable {
                style: Cow::Borrowed(style.as_ref()),
                rels: self.rels(Source::Own),
            }),
            a::TablePropertiesChoice3Choice::TableStyleId(id) => {
                let style = table_style(self.deck.table_styles.as_ref(), Some(id))?;
                let rels = match style {
                    Cow::Borrowed(_) => self.rels(Source::TableStyle),
                    Cow::Owned(_) => &[],
                };
                Some(StyleOfTable { style, rels })
            }
        }
    }

    /// A cell's fill, edges and text styles: the cell's own properties first, then the
    /// parts of `style` covering it, the most specific first.
    pub fn table_cell(
        &self,
        cell: &'a a::TableCell,
        style: Option<&'a a::TableStyle>,
        flags: &a::TableProperties,
        at: CellPosition,
    ) -> AppliedCell<'a> {
        let own = cell.tc_pr.as_deref();
        let parts = style.map(|s| regions(s, flags, at)).unwrap_or_default();
        let table = Source::TableStyle;
        let fill = own
            .and_then(|p| p.fill_properties.as_ref())
            .map(|f| Applied::new(CellFill::Fill(Fill::from(f)), Source::Own))
            .or_else(|| {
                parts.iter().rev().find_map(|(_, p)| {
                    let value = match p.tc_style.as_deref()?.choice.as_ref()? {
                        a::TableStyleCellStyleChoiceChoice::Fill(f) => {
                            CellFill::Fill(Fill::from(f.choice.as_ref()?))
                        }
                        a::TableStyleCellStyleChoiceChoice::FillRef(r) => CellFill::Reference(r),
                    };
                    Some(Applied::new(value, table))
                })
            });
        // An edge of a part is the cell's own edge only where the cell sits on that
        // edge of the part; inside the part its `insideH` and `insideV` stand in.
        let style_edge = |pick: &dyn Fn(
            &'a a::TableCellBorderStyle,
            Extent,
        ) -> Option<&'a a::ThemeableLineStyle>| {
            parts.iter().rev().find_map(|(region, p)| {
                let borders = p.tc_style.as_deref()?.tc_bdr.as_deref()?;
                pick(borders, region.extent())
                    .and_then(edge)
                    .map(|e| Applied::new(e, table))
            })
        };
        let outer = |whole_rows: bool, at_edge: bool| whole_rows || at_edge;
        let own_edge =
            |l: Option<&'a a::LineProperties>| l.map(|l| Applied::new(Edge::Line(l), Source::Own));
        let (first_row, last_row) = (at.row == 0, at.row + 1 == at.row_count);
        let (first_col, last_col) = (at.column == 0, at.column + 1 == at.column_count);
        let columns = |x: Extent| matches!(x, Extent::Column | Extent::Cell);
        let rows = |x: Extent| matches!(x, Extent::Row | Extent::Cell);
        AppliedCell {
            fill,
            left: own_edge(own.and_then(|p| p.ln_l.as_deref())).or_else(|| {
                style_edge(&|b, x| {
                    if outer(columns(x), first_col) {
                        b.left.as_deref()
                    } else {
                        b.inside_v.as_deref()
                    }
                })
            }),
            right: own_edge(own.and_then(|p| p.ln_r.as_deref())).or_else(|| {
                style_edge(&|b, x| {
                    if outer(columns(x), last_col) {
                        b.right.as_deref()
                    } else {
                        b.inside_v.as_deref()
                    }
                })
            }),
            top: own_edge(own.and_then(|p| p.ln_t.as_deref())).or_else(|| {
                style_edge(&|b, x| {
                    if outer(rows(x), first_row) {
                        b.top.as_deref()
                    } else {
                        b.inside_h.as_deref()
                    }
                })
            }),
            bottom: own_edge(own.and_then(|p| p.ln_b.as_deref())).or_else(|| {
                style_edge(&|b, x| {
                    if outer(rows(x), last_row) {
                        b.bottom.as_deref()
                    } else {
                        b.inside_h.as_deref()
                    }
                })
            }),
            diagonal_down: own_edge(own.and_then(|p| p.ln_tl_to_br.as_deref()))
                .or_else(|| style_edge(&|b, _| b.tl2br.as_deref())),
            diagonal_up: own_edge(own.and_then(|p| p.ln_bl_to_tr.as_deref()))
                .or_else(|| style_edge(&|b, _| b.tr2bl.as_deref())),
            cell_3d: own
                .and_then(|p| p.cell3_d.as_deref())
                .map(|c| Applied::new(c, Source::Own))
                .or_else(|| {
                    parts.iter().rev().find_map(|(_, p)| {
                        let c = p.tc_style.as_deref()?.cell3_d.as_deref()?;
                        Some(Applied::new(c, table))
                    })
                }),
            text_styles: parts
                .iter()
                .rev()
                .filter_map(|(_, p)| p.tc_tx_style.as_deref())
                .collect(),
        }
    }
}

impl<'a> Scope<'a> {
    /// The line an edge comes to: a stated `a:ln` as it stands, or the theme line an
    /// `a:lnRef` names with the reference's colour for its `phClr`. `None` for a
    /// reference to a line the theme does not hold.
    pub fn cell_edge(&self, edge: Edge<'a>) -> Option<AppliedLine<'a>> {
        let (line, source, placeholder_color) = match edge {
            Edge::Line(l) => (l, Source::Own, None),
            Edge::Reference(r) => (self.theme_line(r)?, self.theme_source(), r.choice.as_ref()),
        };
        let at = |v| Applied::new(v, source);
        Some(AppliedLine {
            width: line.w.map(|w| at(w.0)),
            fill: line.choice.as_ref().map(|c| {
                Applied::new(
                    Themed {
                        value: Fill::from(c),
                        placeholder_color,
                    },
                    source,
                )
            }),
            dash: line.choice_2.as_ref().map(|v| Applied::new(v, source)),
            join: line.choice_3.as_ref().map(|v| Applied::new(v, source)),
            cap: line.cap.as_ref().map(|v| Applied::new(v, source)),
            compound: line.cmpd.as_ref().map(|v| Applied::new(v, source)),
            alignment: line.algn.as_ref().map(|v| Applied::new(v, source)),
            head_end: line.head_end.as_deref().map(|v| Applied::new(v, source)),
            tail_end: line.tail_end.as_deref().map(|v| Applied::new(v, source)),
        })
    }

    /// The fill a cell fill comes to: a stated fill as it stands, or the theme fill an
    /// `a:fillRef` names with the reference's colour for its `phClr`.
    pub fn cell_fill(
        &self,
        fill: Applied<'a, CellFill<'a>>,
    ) -> Option<Applied<'a, Themed<'a, Fill<'a>>>> {
        match fill.value {
            CellFill::Fill(value) => Some(Applied::new(
                Themed {
                    value,
                    placeholder_color: None,
                },
                fill.source,
            )),
            CellFill::Reference(r) => self.theme_fill(r),
        }
    }

    /// The effects `a:tblBg` gives a table in `style`: its own `a:effect`, or the theme
    /// effect style an `a:effectRef` names, with the reference's colour for its `phClr`.
    pub fn table_background_effects(
        &self,
        style: &'a a::TableStyle,
    ) -> Option<Applied<'a, Themed<'a, Effects<'a>>>> {
        match style.tbl_bg.as_deref()?.choice_2.as_ref()? {
            a::TableBackgroundStyleChoice2Choice::Effect(e) => {
                let value = match e.choice.as_ref()? {
                    a::EffectPropertiesChoiceChoice::EffectLst(l) => Effects::List(l),
                    a::EffectPropertiesChoiceChoice::EffectDag(d) => Effects::Container(d),
                };
                Some(Applied::new(
                    Themed {
                        value,
                        placeholder_color: None,
                    },
                    Source::TableStyle,
                ))
            }
            a::TableBackgroundStyleChoice2Choice::EffectRef(r) => self.theme_effects(r),
        }
    }

    /// The fill `a:tblBg` lays under every cell of a table in `style`, if it states one.
    pub fn table_background(
        &self,
        style: &'a a::TableStyle,
    ) -> Option<Applied<'a, Themed<'a, Fill<'a>>>> {
        let fill = match style.tbl_bg.as_deref()?.choice.as_ref()? {
            a::TableBackgroundStyleChoiceChoice::Fill(f) => {
                CellFill::Fill(Fill::from(f.choice.as_ref()?))
            }
            a::TableBackgroundStyleChoiceChoice::FillRef(r) => CellFill::Reference(r),
        };
        self.cell_fill(Applied::new(fill, Source::TableStyle))
    }
}
