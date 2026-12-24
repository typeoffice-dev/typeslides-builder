//! One cell of a `DataTable` by itself: the table cell (`a:tc`) that what the call states of
//! the cell writes, and what the call states to write a given one. A cell is stated in its item
//! of `rows` and its entry of `cells`, so a change of one is written there and nothing of the
//! rest of the table is read or compared.
//!
//! What an item can state goes into the item (`text`, `colSpan`, `rowSpan`, `fill`, `border`);
//! what is left is the entry of `cells`, taken as the residue against what the item then writes,
//! as `raise` takes it for a whole table.

use std::collections::BTreeMap;

use super::js;
use super::merge::{deep_merge, residue, strip_nulls};
use super::raise::materialise;
use super::raise_table::{cell_text, look_of};
use super::table::{CellSpec, EDGES, Grid, covered_cell, end_mark, grid};
use crate::Registry;
use crate::convenience;
use crate::restructure::{Colors, fold_paragraphs};
use typecore_registry::node::{Child, Node, Prop};

type Props = BTreeMap<String, Prop>;

const CELL: &str = "a:CT_TableCell";
const BODY: &str = "a:CT_TextBody";
const PARAGRAPH: &str = "a:CT_TextParagraph";

/// The content of a paragraph: the props of its kinds, each with the element that writes one and
/// the type it is written as, in the order the kinds are written when each has a list of its own.
const CONTENT: [(&str, &str, &str); 3] = [
    ("br", "Br", "a:CT_TextLineBreak"),
    ("fld", "Field", "a:CT_TextField"),
    ("r", "R", "a:CT_RegularTextRun"),
];
/// The prop a paragraph holds content of several kinds in, in order.
const MIXED: &str = "choice";

/// A place of a `DataTable`'s grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridPlace {
    /// The cell the item numbered `item` of the row's list states.
    Cell {
        item: usize,
        /// The rows and the columns it spans.
        rows: usize,
        columns: usize,
    },
    /// A place the cell at `origin` (row, column) spans over.
    Covered { origin: (usize, usize) },
}

/// Which place of its row's list states each cell of a `DataTable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataGrid(Vec<Vec<GridPlace>>);

impl DataGrid {
    /// The table's rows and columns.
    #[must_use]
    pub fn size(&self) -> (usize, usize) {
        (self.0.len(), self.0.first().map_or(0, Vec::len))
    }

    /// What stands at (`row`, `column`), from 0; none outside the table.
    #[must_use]
    pub fn at(&self, row: usize, column: usize) -> Option<GridPlace> {
        self.0.get(row)?.get(column).copied()
    }

    /// Where the cell that stands at or spans over (`row`, `column`) stands.
    #[must_use]
    pub fn origin(&self, row: usize, column: usize) -> Option<(usize, usize)> {
        Some(match self.at(row, column)? {
            GridPlace::Cell { .. } => (row, column),
            GridPlace::Covered { origin } => origin,
        })
    }
}

/// What a `DataTable` call states at one place of its grid.
#[derive(Debug, Clone, PartialEq)]
pub struct StatedCell {
    pub place: StatedPlace,
    /// Its entry of `cells`, merged over what the place writes.
    pub residue: Props,
}

/// What stands at a place of a `DataTable`'s grid.
#[derive(Debug, Clone, PartialEq)]
pub enum StatedPlace {
    /// A cell, by its item of `rows`: its text, or its spec.
    Item(Prop),
    /// The place (`row`, `column`) the cell at `origin` spans over, which has no item.
    Covered {
        origin: (usize, usize),
        row: usize,
        column: usize,
    },
}

impl StatedPlace {
    /// The table cell the place writes before its entry of `cells` is merged.
    fn cell(&self) -> Result<Props, String> {
        match self {
            StatedPlace::Item(item) => CellSpec::of(item).map(CellSpec::cell),
            StatedPlace::Covered {
                origin,
                row,
                column,
            } => Ok(covered_cell(*origin, *row, *column)),
        }
    }
}

/// One paragraph of a cell: where the call states it, and its runs' texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellParagraph {
    /// Where what is stated last of the paragraph stands: the item for one its text writes.
    pub at: TextAt,
    pub texts: Vec<CellText>,
}

/// One run's text of a cell, and where the call states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellText {
    /// How many characters of its paragraph stand before it, a line break counting as one.
    pub from: usize,
    pub text: String,
    pub at: TextAt,
}

/// Where a call states a paragraph or a run's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextAt {
    /// In the item's text.
    Item,
    /// At this path of the item's `props`.
    Props(Vec<String>),
    /// At this path of the cell's entry of `cells`.
    Entry(Vec<String>),
}

/// Puts `cell`, stated at (`row`, `column`) of `grid`, into the props of its `DataTable` call;
/// `cells` leaves the call with its last entry.
///
/// # Errors
///
/// A cell the props have no item for.
pub fn state_cell(
    props: &mut Props,
    grid: &DataGrid,
    (row, column): (usize, usize),
    cell: StatedCell,
) -> Result<(), String> {
    let key = cell_key(row, column);
    if let StatedPlace::Item(said) = cell.place {
        let Some(GridPlace::Cell { item, .. }) = grid.at(row, column) else {
            return Err(format!("no item of rows states {key}"));
        };
        let place = match props.get_mut("rows") {
            Some(Prop::List(rows)) => match rows.get_mut(row) {
                Some(Prop::List(items)) => items.get_mut(item),
                _ => None,
            },
            _ => None,
        };
        *place.ok_or_else(|| format!("no item of rows states {key}"))? = said;
    }
    match props.get_mut("cells") {
        Some(Prop::Object(cells)) if cell.residue.is_empty() => {
            if cells.remove(&key).is_some() && cells.is_empty() {
                props.remove("cells");
            }
        }
        Some(Prop::Object(cells)) => {
            cells.insert(key, Prop::Object(cell.residue));
        }
        _ if cell.residue.is_empty() => {}
        _ => {
            let cells = Props::from([(key, Prop::Object(cell.residue))]);
            props.insert("cells".into(), Prop::Object(cells));
        }
    }
    Ok(())
}

/// The key `cells` names the cell at (`row`, `column`) by, both from 0.
#[must_use]
pub fn cell_key(row: usize, column: usize) -> String {
    format!("r{}c{}", row + 1, column + 1)
}

/// The key `cells` names the row `row` by, from 0.
#[must_use]
pub fn row_key(row: usize) -> String {
    format!("r{}", row + 1)
}

impl Registry {
    /// Which items of `rows` state the cells of the `DataTable` call whose props are `props`.
    ///
    /// # Errors
    ///
    /// Why the props write no table.
    pub fn data_grid(&self, props: &Props) -> Result<DataGrid, String> {
        let (Some(Prop::List(rows)), Some(Prop::List(columns))) =
            (props.get("rows"), props.get("columns"))
        else {
            return Err("a DataTable has rows and columns".into());
        };
        let places = grid(rows, columns.len())?.into_iter().map(|row| {
            row.into_iter()
                .map(|place| match place {
                    Grid::Cell { item, spec } => GridPlace::Cell {
                        item,
                        rows: spec.row_span,
                        columns: spec.col_span,
                    },
                    Grid::Covered { origin } => GridPlace::Covered { origin },
                })
                .collect()
        });
        Ok(DataGrid(places.collect()))
    }

    /// What the `DataTable` call whose props are `props` and whose grid is `grid` states at
    /// (`row`, `column`); none outside the table.
    #[must_use]
    pub fn stated_cell(
        &self,
        props: &Props,
        grid: &DataGrid,
        row: usize,
        column: usize,
    ) -> Option<StatedCell> {
        let place = match grid.at(row, column)? {
            GridPlace::Cell { item, .. } => {
                let Some(Prop::List(rows)) = props.get("rows") else {
                    return None;
                };
                let Prop::List(items) = rows.get(row)? else {
                    return None;
                };
                StatedPlace::Item(items.get(item)?.clone())
            }
            GridPlace::Covered { origin } => StatedPlace::Covered {
                origin,
                row,
                column,
            },
        };
        let residue = match props.get("cells") {
            Some(Prop::Object(cells)) => match cells.get(&cell_key(row, column)) {
                Some(Prop::Object(o)) => o.clone(),
                _ => Props::new(),
            },
            _ => Props::new(),
        };
        Some(StatedCell { place, residue })
    }

    /// The table cell `cell` writes, its conveniences resolved.
    ///
    /// # Errors
    ///
    /// What of the item writes no cell.
    pub fn cell_written(&self, cell: &StatedCell) -> Result<Props, String> {
        Ok(self.cell_form(deep_merge(cell.place.cell()?, cell.residue.clone())))
    }

    /// What a call states to write `wanted` at `place`: the item of `place` with what an item
    /// can state changed where `wanted` differs, and the rest as the entry of `cells`.
    ///
    /// # Errors
    ///
    /// What of the item writes no cell, and a cell no entry writes.
    pub fn cell_stating(&self, place: &StatedPlace, wanted: &Props) -> Result<StatedCell, String> {
        let wanted = self.cell_form(wanted.clone());
        let stated = match place {
            StatedPlace::Item(item) => StatedPlace::Item(self.item_stating(item, &wanted)?),
            covered => covered.clone(),
        };
        if let Some(cell) = self.stated_as(stated, &wanted)? {
            return Ok(cell);
        }
        // Props the item states beside its text can write what no entry of `cells` takes back
        // (a convenience under another name than the value it writes): the entry then holds
        // all of the cell the item does not.
        let bare = match place {
            StatedPlace::Item(Prop::Object(item)) => {
                let mut item = item.clone();
                item.remove("props");
                StatedPlace::Item(self.item_stating(&Prop::Object(item), &wanted)?)
            }
            other => other.clone(),
        };
        self.stated_as(bare, &wanted)?
            .ok_or_else(|| "no entry of cells writes the cell".into())
    }

    /// `place` with the entry of `cells` that makes it write `wanted`; none where no entry does.
    fn stated_as(&self, place: StatedPlace, wanted: &Props) -> Result<Option<StatedCell>, String> {
        let raw = place.cell()?;
        let rest = residue(&self.cell_form(raw.clone()), wanted);
        // The residue is laid on the cell as it is merged into: where that writes a list of
        // one item, the residue holds the merged list whole.
        let Prop::Object(residue) =
            materialise(&Prop::Object(strip_nulls(raw)), Prop::Object(rest))
        else {
            return Ok(None);
        };
        let stated = StatedCell { place, residue };
        Ok((self.cell_written(&stated)? == *wanted).then_some(stated))
    }

    /// `item` stating what an item can of the cell `wanted`: its text, its spans, its fill and
    /// its four edges where they are alike. What the item says already stays as it is written.
    fn item_stating(&self, item: &Prop, wanted: &Props) -> Result<Prop, String> {
        let plain = !matches!(item, Prop::Object(_));
        let mut spec = match item {
            Prop::Object(o) => o.clone(),
            Prop::Null => Props::new(),
            other => Props::from([("text".to_string(), other.clone())]),
        };
        let said = spec.get("text").filter(|t| **t != Prop::Null);
        let text = cell_text(wanted);
        if said.map(js::string).unwrap_or_default() != text {
            let number = matches!(said, Some(Prop::Number(_)));
            spec.insert("text".into(), text_prop(text, number));
        }
        for (span, name) in [("gridSpan", "colSpan"), ("rowSpan", "rowSpan")] {
            match wanted.get(span) {
                Some(Prop::Number(n)) if *n > 1.0 => {
                    spec.insert(name.into(), Prop::Number(*n));
                }
                _ => {
                    spec.remove(name);
                }
            }
        }
        let none = Props::new();
        let of = |cell: &Props| -> Props {
            match cell.get("tcPr") {
                Some(Prop::Object(pr)) => pr.clone(),
                _ => none.clone(),
            }
        };
        let wanted = of(wanted);
        let written = CellSpec::of(&Prop::Object(spec.clone()))?.cell();
        let now = look_of(&of(&self.cell_form(written)));
        let look = look_of(&wanted);
        for name in ["fill", "border"] {
            match look.get(name) {
                Some(value) if now.get(name) != Some(value) => {
                    spec.insert(name.into(), value.clone());
                }
                Some(_) => {}
                // Edges that are not all alike are the entry's, over the border the item has.
                None if name == "border" && EDGES.iter().any(|e| wanted.contains_key(*e)) => {}
                None => {
                    spec.remove(name);
                }
            }
        }
        if plain && spec.keys().all(|k| k == "text") {
            return Ok(spec.remove("text").unwrap_or(Prop::Null));
        }
        // A plain item's empty text is stated by the object it becomes with no text.
        if plain && spec.get("text") == Some(&Prop::String(String::new())) {
            spec.remove("text");
        }
        Ok(Prop::Object(spec))
    }

    /// The paragraphs of the table cell `cell` as the `P` elements that write them, lengths and
    /// sizes with their units; none for words of a form no element writes. The end mark a cell
    /// with no text writes of itself is left out.
    #[must_use]
    pub fn cell_paragraphs(&self, cell: &Props) -> Option<Vec<Node>> {
        let cell = self.cell_form(cell.clone());
        let Some(Prop::Object(body)) = cell.get("txBody") else {
            return None;
        };
        let items = match body.get("p") {
            Some(Prop::List(items)) => items.clone(),
            Some(one) => vec![one.clone()],
            None => return None,
        };
        let mut items = items
            .into_iter()
            .map(|p| match p {
                Prop::Object(o) => Some(listed(o)),
                Prop::Bool(true) => Some(Props::new()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        if let [only] = items.as_mut_slice()
            && only.len() == 1
            && only.get("endParaRPr") == Some(&end_mark())
        {
            only.clear();
        }
        let mut body = Props::from([(
            "p".to_string(),
            Prop::List(items.into_iter().map(Prop::Object).collect()),
        )]);
        self.print_unit_fields(BODY, &mut body);
        fold_paragraphs(body.get("p")?, Colors { scheme: true })?
            .into_iter()
            .map(|child| match child {
                Child::Node(p) => Some(p.into_inner()),
                Child::Text(_) => None,
            })
            .collect()
    }

    /// The table cell `cell` with the paragraphs the `P` elements `paragraphs` write for its
    /// words, everything else of it as it was. A cell left with one empty paragraph that states
    /// nothing takes the end mark a cell with no text writes.
    ///
    /// # Errors
    ///
    /// An element that is no paragraph, run, field or line break, and a prop its element does
    /// not take.
    pub fn cell_with_paragraphs(&self, cell: &Props, paragraphs: &[Node]) -> Result<Props, String> {
        let mut items = paragraphs
            .iter()
            .map(paragraph_props)
            .collect::<Result<Vec<_>, _>>()?;
        if let [only] = items.as_mut_slice()
            && only.is_empty()
        {
            only.insert("endParaRPr".into(), end_mark());
        }
        let mut out = cell.clone();
        let mut body = match out.remove("txBody") {
            Some(Prop::Object(body)) => body,
            _ => Props::from([
                ("bodyPr".to_string(), Prop::Bool(true)),
                ("lstStyle".to_string(), Prop::Bool(true)),
            ]),
        };
        body.insert(
            "p".into(),
            Prop::List(items.into_iter().map(Prop::Object).collect()),
        );
        out.insert("txBody".into(), Prop::Object(body));
        Ok(self.cell_form(out))
    }

    /// Where the call states each paragraph of `cell` and the text of each of its runs: what a
    /// letter typed into a run changes and nothing else. An empty paragraph the item's empty
    /// text writes holds that text. None where the words are not as [`Self::cell_paragraphs`]
    /// reads them, as for a text a convenience states.
    #[must_use]
    pub fn cell_texts(&self, cell: &StatedCell) -> Option<Vec<CellParagraph>> {
        let entry = Prop::Object(cell.residue.clone());
        let (text, props) = match &cell.place {
            StatedPlace::Item(Prop::Object(spec)) => (
                spec.get("text").map(js::string).unwrap_or_default(),
                spec.get("props").cloned().unwrap_or(Prop::Null),
            ),
            StatedPlace::Item(Prop::Null) | StatedPlace::Covered { .. } => {
                (String::new(), Prop::Null)
            }
            StatedPlace::Item(text) => (js::string(text), Prop::Null),
        };
        let own = Prop::Object(CellSpec::plain(text.clone()).cell());
        let layers: Vec<Layer> = [
            (TextAt::Entry(Vec::new()), &entry),
            (TextAt::Props(Vec::new()), &props),
            (TextAt::Item, &own),
        ]
        .into_iter()
        .filter(|(_, value)| matches!(value, Prop::Object(_)))
        .map(|(at, value)| Layer { at, value })
        .collect();
        let mut out = Vec::new();
        for paragraph in items(step(&step(&layers, "txBody"), "p")) {
            let mut texts = run_texts(&paragraph)?;
            let marked = step(&paragraph, "endParaRPr")
                .first()
                .is_some_and(|mark| mark.at != TextAt::Item);
            let bare = CONTENT.iter().map(|(kind, ..)| *kind).chain([MIXED]);
            if text.is_empty()
                && !marked
                && bare.clone().all(|kind| step(&paragraph, kind).is_empty())
                && matches!(cell.place, StatedPlace::Item(_))
                && paragraph.last().is_some_and(|l| l.at == TextAt::Item)
            {
                texts.push(CellText {
                    from: 0,
                    text: String::new(),
                    at: TextAt::Item,
                });
            }
            let at = paragraph.first().map_or(TextAt::Item, |l| l.at.clone());
            out.push(CellParagraph { at, texts });
        }
        let said: Vec<String> = out
            .iter()
            .map(|p| p.texts.iter().map(|t| t.text.as_str()).collect())
            .collect();
        let read: Vec<String> = self
            .cell_paragraphs(&self.cell_written(cell).ok()?)?
            .iter()
            .map(|p| p.children.iter().map(run_text).collect())
            .collect();
        (said == read).then_some(out)
    }

    /// A table cell's props in one form of the forms that write the same cell.
    fn cell_form(&self, cell: Props) -> Props {
        let mut cell = strip_nulls(cell);
        self.canonical_props(CELL, &mut cell);
        // Cell properties that state nothing are the empty element a cell always has.
        if cell
            .get("tcPr")
            .is_some_and(|pr| *pr == Prop::Object(Props::new()))
        {
            cell.insert("tcPr".into(), Prop::Bool(true));
        }
        cell
    }
}

/// One of the objects a cell is merged from, the topmost first: where the call states it, and
/// its value at the place read.
#[derive(Clone)]
struct Layer<'v> {
    at: TextAt,
    value: &'v Prop,
}

impl<'v> Layer<'v> {
    fn below(&self, step: String, value: &'v Prop) -> Layer<'v> {
        let mut at = self.at.clone();
        if let TextAt::Props(path) | TextAt::Entry(path) = &mut at {
            path.push(step);
        }
        Layer { at, value }
    }
}

/// The value at `key` of what `layers` merge to, still in layers: an object lies over an
/// object, any other value ends what lies under it, and `null` takes it out.
fn step<'v>(layers: &[Layer<'v>], key: &str) -> Vec<Layer<'v>> {
    let mut out: Vec<Layer<'v>> = Vec::new();
    for layer in layers {
        let Prop::Object(o) = layer.value else {
            break;
        };
        match o.get(key) {
            None => {}
            Some(Prop::Null) => break,
            Some(value @ Prop::Object(_)) => out.push(layer.below(key.to_string(), value)),
            Some(_) if !out.is_empty() => break,
            Some(value) => {
                out.push(layer.below(key.to_string(), value));
                break;
            }
        }
    }
    out
}

/// The items of a value in layers: a list's, or the one value.
fn items(value: Vec<Layer<'_>>) -> Vec<Vec<Layer<'_>>> {
    match value.first() {
        None => Vec::new(),
        Some(Layer {
            value: Prop::List(items),
            ..
        }) => {
            let list = &value[0];
            items
                .iter()
                .enumerate()
                .map(|(i, v)| vec![list.below(i.to_string(), v)])
                .collect()
        }
        Some(_) => vec![value],
    }
}

/// The texts of a paragraph's runs, each where it is stated; none where one is no string.
fn run_texts(paragraph: &[Layer<'_>]) -> Option<Vec<CellText>> {
    let mut content: Vec<(&str, Vec<Layer<'_>>)> = Vec::new();
    let mixed = step(paragraph, MIXED);
    for item in items(mixed) {
        for (kind, ..) in CONTENT {
            let of = step(&item, kind);
            if !of.is_empty() {
                content.push((kind, of));
            }
        }
    }
    if content.is_empty() {
        for (kind, ..) in CONTENT {
            content.extend(
                items(step(paragraph, kind))
                    .into_iter()
                    .map(|of| (kind, of)),
            );
        }
    }
    let mut from = 0;
    let mut out = Vec::new();
    for (kind, of) in content {
        if kind == "br" {
            from += 1;
            continue;
        }
        let text = step(&of, "t");
        let Some(layer) = text.first() else {
            continue;
        };
        let Prop::String(t) = layer.value else {
            return None;
        };
        if kind == "r" {
            out.push(CellText {
                from,
                text: t.clone(),
                at: layer.at.clone(),
            });
        }
        from += t.chars().count();
    }
    Some(out)
}

/// The characters of `child` a run of a paragraph writes.
fn run_text(child: &Child) -> String {
    match child {
        Child::Text(t) => t.clone(),
        Child::Node(n) if n.component == "R" => n
            .children
            .iter()
            .map(|c| match c {
                Child::Text(t) => t.as_str(),
                Child::Node(_) => "",
            })
            .collect(),
        Child::Node(_) => String::new(),
    }
}

/// `text` as an item states it: as the number that is spelled so where the item held a number.
fn text_prop(text: String, number: bool) -> Prop {
    if number
        && let Ok(n) = text.parse::<f64>()
        && js::string(&Prop::Number(n)) == text
    {
        return Prop::Number(n);
    }
    Prop::String(text)
}

/// A paragraph's props with its content as lists, content of several kinds as one list in the
/// order it is written.
fn listed(mut paragraph: Props) -> Props {
    let list = |v: Prop| match v {
        Prop::List(items) => items,
        one => vec![one],
    };
    let mut kinds: Vec<(&str, Vec<Prop>)> = CONTENT
        .iter()
        .filter_map(|(kind, ..)| Some((*kind, list(paragraph.remove(*kind)?))))
        .collect();
    match (kinds.len(), paragraph.remove(MIXED)) {
        (0, None) => {}
        (0, Some(mixed)) => {
            paragraph.insert(MIXED.into(), Prop::List(list(mixed)));
        }
        (1, None) => {
            let (kind, items) = kinds.remove(0);
            paragraph.insert(kind.into(), Prop::List(items));
        }
        (_, mixed) => {
            let mut all: Vec<Prop> = kinds
                .into_iter()
                .flat_map(|(kind, items)| {
                    items
                        .into_iter()
                        .map(move |v| Prop::Object(Props::from([(kind.to_string(), v)])))
                })
                .collect();
            all.extend(mixed.map(list).unwrap_or_default());
            paragraph.insert(MIXED.into(), Prop::List(all));
        }
    }
    paragraph
}

/// The paragraph (`a:p`) the `P` element `node` writes.
fn paragraph_props(node: &Node) -> Result<Props, String> {
    if node.component != "P" {
        return Err(format!("{} is no paragraph", node.component));
    }
    let mut out = expanded(PARAGRAPH, node)?;
    let mut content = Vec::with_capacity(node.children.len());
    for child in &node.children {
        content.push(match child {
            Child::Text(t) => (
                "r",
                Props::from([("t".to_string(), Prop::String(t.clone()))]),
            ),
            Child::Node(n) => {
                let Some((kind, _, ct)) = CONTENT.iter().find(|(_, c, _)| *c == n.component) else {
                    return Err(format!("{} is no content of a paragraph", n.component));
                };
                let mut props = expanded(ct, n)?;
                let mut text = String::new();
                for child in &n.children {
                    let Child::Text(t) = child else {
                        return Err(format!("{} holds text", n.component));
                    };
                    text.push_str(t);
                }
                if !n.children.is_empty() {
                    props.insert("t".into(), Prop::String(text));
                }
                (*kind, props)
            }
        });
    }
    let one_kind = content.windows(2).all(|w| w[0].0 == w[1].0);
    match content.first() {
        None => {}
        Some((kind, _)) if one_kind => {
            let kind = (*kind).to_string();
            let items = content.into_iter().map(|(_, o)| Prop::Object(o)).collect();
            out.insert(kind, Prop::List(items));
        }
        Some(_) => {
            let items = content
                .into_iter()
                .map(|(kind, o)| Prop::Object(Props::from([(kind.to_string(), Prop::Object(o))])))
                .collect();
            out.insert(MIXED.into(), Prop::List(items));
        }
    }
    Ok(out)
}

/// The props of `node`, an element of type `ct`, its conveniences resolved.
fn expanded(ct: &str, node: &Node) -> Result<Props, String> {
    convenience::expand(ct, &strip_nulls(node.props.clone())).map_err(|problems| {
        let said: Vec<String> = problems.iter().map(|p| p.message().to_string()).collect();
        format!("{}: {}", node.component, said.join("; "))
    })
}
