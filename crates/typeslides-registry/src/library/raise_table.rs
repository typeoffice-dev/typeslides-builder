//! `raise` for a table (R7): a graphic frame whose graphic is a table offered as `DataTable`,
//! its grid as `columns`, its cells' text as `rows`, and what a cell or a row states beyond
//! what `DataTable` writes as that cell's or row's `cells` residue, so a cell's run
//! properties stay with the cell instead of the whole table being restated.

use std::collections::BTreeMap;

use super::merge::residue;
use super::raise::materialise;
use super::table::EDGES;
use crate::Registry;
use crate::contract::DESIGN_PROP;
use crate::meta::library_records;
use crate::restructure::{Colors, FILL_VARIANTS, fold_fill, fold_line};
use typecore_registry::node::{Node, Prop};

type Props = BTreeMap<String, Prop>;

impl Registry {
    /// The `DataTable` call that expands to the graphic frame `node`, whose canonical form
    /// is `target`, when one does.
    pub(super) fn raise_table(&self, node: &Node, target: &Node) -> Option<Node> {
        // A node an import's tree has already taken the registry's defaults out of (R1) is
        // compared with the expansion without them too, so the residue does not restate the
        // empty elements the registry writes where they are absent.
        let r1 = self.without_defaults(target) == *target;
        self.raise_table_as(node, target, r1)
    }

    /// `raise_table` with both sides without their registry defaults when `r1`; the call is
    /// offered when it expands back to `original` in that form.
    fn raise_table_as(&self, node: &Node, original: &Node, r1: bool) -> Option<Node> {
        let record = library_records().iter().find(|r| r.name == "DataTable")?;
        let form = |n: Node| if r1 { self.without_defaults(&n) } else { n };
        let target = &form(original.clone());
        let tbl = table(&target.props)?;
        let mut props = lifted(tbl)?;
        props.extend(frame_and_name(&target.props));
        // A contract's call names its design.
        if let Some(contract) = self.contract(record.name) {
            props.insert(
                DESIGN_PROP.to_string(),
                Prop::String(contract.default_design.to_string()),
            );
        }
        if let Some(Prop::List(rows)) = props.get_mut("rows") {
            lift_looks(tbl, rows);
        }
        let mut call = Node {
            component: record.name.to_string(),
            key: node.key.clone(),
            props,
            children: Vec::new().into(),
            source: node.source.clone(),
            call_stack: node.call_stack.clone(),
            map_items: node.map_items.clone(),
            path: node.path.clone(),
        };
        let expanded = form(self.normalized(&self.expand(&call).ok()?));
        let mut cells = Props::new();
        let rows = list(tbl.get("tr")?);
        let written = list(table(&expanded.props)?.get("tr")?);
        if rows.len() != written.len() {
            return None;
        }
        for (r, (row, wrote)) in rows.iter().zip(&written).enumerate() {
            let (Prop::Object(row), Prop::Object(wrote)) = (row, wrote) else {
                return None;
            };
            let (tcs, wrote_tcs) = (list(row.get("tc")?), list(wrote.get("tc")?));
            if tcs.len() != wrote_tcs.len() {
                return None;
            }
            for (c, (tc, wrote_tc)) in tcs.iter().zip(&wrote_tcs).enumerate() {
                let (Prop::Object(tc), Prop::Object(wrote_tc)) = (tc, wrote_tc) else {
                    return None;
                };
                let rest = residue(wrote_tc, tc);
                if !rest.is_empty() {
                    cells.insert(format!("r{}c{}", r + 1, c + 1), Prop::Object(rest));
                }
            }
            let without = |o: &Props| -> Props {
                o.iter()
                    .filter(|(k, _)| *k != "tc")
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            };
            let rest = residue(&without(wrote), &without(row));
            if !rest.is_empty() {
                cells.insert(format!("r{}", r + 1), Prop::Object(rest));
            }
        }
        if !cells.is_empty() {
            call.props.insert("cells".into(), Prop::Object(cells));
        }
        // What the frame and the table state besides their rows: the rows are the cells'
        // residue's, so the table's residue compares everything but them.
        let raw = self.expand(&call).ok()?;
        let with_cells = form(self.normalized(&raw));
        let mut target_rest = target.props.clone();
        let mut wrote_rest = with_cells.props.clone();
        set_rows(&mut target_rest, Prop::Null);
        set_rows(&mut wrote_rest, Prop::Null);
        // Laid on the expansion as it is merged into: where that writes a list of one item
        // (the grid's columns), the residue holds the merged list whole.
        let rest = match materialise(
            &Prop::Object(self.resolved(&raw).props),
            Prop::Object(residue(&wrote_rest, &target_rest)),
        ) {
            Prop::Object(o) => o,
            _ => return None,
        };
        if !rest.is_empty() {
            call.props.insert("shape".into(), Prop::Object(rest));
        }
        let back = form(self.normalized(&self.expand(&call).ok()?));
        (back == *target).then_some(call)
    }

    /// `node` with the values the registry writes where they are absent left out (R1).
    fn without_defaults(&self, node: &Node) -> Node {
        self.omit_defaults(node).unwrap_or_else(|| node.clone())
    }
}

/// The frame and the name `DataTable` takes from a graphic frame's transform and its
/// name: a transform of an offset and an extent only, which `frame` writes.
fn frame_and_name(props: &Props) -> Props {
    let mut out = Props::new();
    if let Some(Prop::Object(xfrm)) = props.get("xfrm")
        && xfrm.len() == 2
        && let (Some(Prop::Object(off)), Some(Prop::Object(ext))) =
            (xfrm.get("off"), xfrm.get("ext"))
        && off.len() == 2
        && ext.len() == 2
        && let (Some(x), Some(y), Some(w), Some(h)) =
            (off.get("x"), off.get("y"), ext.get("cx"), ext.get("cy"))
    {
        out.insert(
            "frame".into(),
            Prop::Object(Props::from([
                ("x".to_string(), x.clone()),
                ("y".to_string(), y.clone()),
                ("width".to_string(), w.clone()),
                ("height".to_string(), h.clone()),
            ])),
        );
    }
    if let Some(name @ Prop::String(n)) = get(props, &["nvGraphicFramePr", "cNvPr", "name"])
        && !n.is_empty()
    {
        out.insert("name".into(), name.clone());
    }
    out
}

/// Each cell's fill and border, where its cell properties state them as `fill` and `border`
/// write them (a fill variant the convenience folds, four equal edges the `line` convenience
/// folds whole), as the cell spec's `fill` and `border`.
fn lift_looks(tbl: &Props, rows: &mut [Prop]) {
    let Some(tr) = tbl.get("tr") else { return };
    for (row, specs) in list(tr).iter().zip(rows.iter_mut()) {
        let (Prop::Object(row), Prop::List(specs)) = (row, specs) else {
            continue;
        };
        let Some(tc) = row.get("tc") else { continue };
        let origins = list(tc).into_iter().filter(|tc| match tc {
            Prop::Object(o) => !["hMerge", "vMerge"]
                .iter()
                .any(|k| matches!(o.get(*k), Some(Prop::Bool(true)))),
            _ => false,
        });
        for (tc, spec) in origins.zip(specs.iter_mut()) {
            let Prop::Object(tc) = tc else { continue };
            let Some(Prop::Object(pr)) = tc.get("tcPr") else {
                continue;
            };
            let look = look_of(pr);
            if look.is_empty() {
                continue;
            }
            let mut object = match std::mem::replace(spec, Prop::Null) {
                Prop::Object(o) => o,
                Prop::String(t) => Props::from([("text".to_string(), Prop::String(t))]),
                other => Props::from([("text".to_string(), other)]),
            };
            object.extend(look);
            *spec = Prop::Object(object);
        }
    }
}

/// The `fill` and `border` that write what of a cell's properties they can write exactly.
pub(super) fn look_of(pr: &Props) -> Props {
    let colors = Colors { scheme: true };
    let mut out = Props::new();
    let variants: Vec<(&String, &Prop)> = pr
        .iter()
        .filter(|(k, _)| FILL_VARIANTS.contains(&k.as_str()))
        .collect();
    if let [(variant, value)] = variants[..]
        && let Some(fill) = fold_fill(variant, value, colors)
    {
        out.insert("fill".into(), fill);
    }
    let edges: Vec<Option<&Prop>> = EDGES.iter().map(|e| pr.get(*e)).collect();
    if let Some(Some(Prop::Object(first))) = edges.first()
        && edges.iter().all(|e| *e == edges[0])
        && let Some((line, rest)) = fold_line(first, colors)
        && rest.is_empty()
    {
        out.insert("border".into(), line);
    }
    out
}

/// A graphic frame's table, from its props in canonical form.
pub(super) fn table(props: &Props) -> Option<&Props> {
    let Prop::Object(graphic) = props.get("graphic")? else {
        return None;
    };
    let Prop::Object(data) = graphic.get("graphicData")? else {
        return None;
    };
    match data.get("tbl")? {
        Prop::Object(t) => Some(t),
        Prop::List(items) => match items.as_slice() {
            [Prop::Object(t)] => Some(t),
            _ => None,
        },
        _ => None,
    }
}

/// Puts `rows` in place of a graphic frame's table rows.
fn set_rows(props: &mut Props, rows: Prop) {
    let Some(Prop::Object(graphic)) = props.get_mut("graphic") else {
        return;
    };
    let Some(Prop::Object(data)) = graphic.get_mut("graphicData") else {
        return;
    };
    let t = match data.get_mut("tbl") {
        Some(Prop::Object(t)) => t,
        Some(Prop::List(items)) => match items.as_mut_slice() {
            [Prop::Object(t)] => t,
            _ => return,
        },
        _ => return,
    };
    t.insert("tr".into(), rows);
}

/// A field that may repeat, as its items: a list, or one item.
fn list(p: &Prop) -> Vec<Prop> {
    match p {
        Prop::List(items) => items.clone(),
        one => vec![one.clone()],
    }
}

fn get<'p>(o: &'p Props, path: &[&str]) -> Option<&'p Prop> {
    let (first, rest) = path.split_first()?;
    let here = o.get(*first)?;
    if rest.is_empty() {
        return Some(here);
    }
    match here {
        Prop::Object(inner) => get(inner, rest),
        _ => None,
    }
}

/// The props `DataTable` is called with for `tbl`: its column widths, its rows of cell text
/// with their spans, its row heights, and its table style and the style options it turns on.
fn lifted(tbl: &Props) -> Option<Props> {
    let grid = list(get(tbl, &["tblGrid", "gridCol"])?);
    let columns: Vec<Prop> = grid
        .iter()
        .map(|c| match c {
            Prop::Object(c) => c.get("w").cloned(),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let mut rows = Vec::new();
    let mut heights = Vec::new();
    for row in list(tbl.get("tr")?) {
        let Prop::Object(row) = row else { return None };
        heights.push(row.get("h")?.clone());
        let mut cells = Vec::new();
        for tc in list(row.get("tc")?) {
            let Prop::Object(tc) = tc else { return None };
            let flag = |k: &str| matches!(tc.get(k), Some(Prop::Bool(true)));
            // A covered cell is the one its origin spans; `DataTable` fills it in.
            if flag("hMerge") || flag("vMerge") {
                continue;
            }
            let text = cell_text(&tc);
            let span = |k: &str| match tc.get(k) {
                Some(Prop::Number(n)) if *n > 1.0 => Some(Prop::Number(*n)),
                _ => None,
            };
            let (col_span, row_span) = (span("gridSpan"), span("rowSpan"));
            if col_span.is_none() && row_span.is_none() {
                cells.push(Prop::String(text));
                continue;
            }
            let mut spec = Props::from([("text".to_string(), Prop::String(text))]);
            if let Some(n) = col_span {
                spec.insert("colSpan".into(), n);
            }
            if let Some(n) = row_span {
                spec.insert("rowSpan".into(), n);
            }
            cells.push(Prop::Object(spec));
        }
        rows.push(Prop::List(cells));
    }
    let mut out = Props::from([
        ("columns".to_string(), Prop::List(columns)),
        ("rows".to_string(), Prop::List(rows)),
    ]);
    if heights.iter().all(|h| *h == heights[0]) {
        out.insert("rowHeight".into(), heights[0].clone());
    } else {
        out.insert("rowHeights".into(), Prop::List(heights));
    }
    let pr = match tbl.get("tblPr") {
        Some(Prop::Object(pr)) => pr.clone(),
        _ => Props::new(),
    };
    let on = |k: &str| Prop::Bool(matches!(pr.get(k), Some(Prop::Bool(true))));
    out.insert("header".into(), on("firstRow"));
    out.insert("banded".into(), on("bandRow"));
    if let Some(style) = pr.get("tableStyleId") {
        out.insert("style".into(), style.clone());
    }
    Some(out)
}

/// The text of a cell whose body is one paragraph of one run, or of an empty paragraph;
/// any other body is left to the cell's residue, under an empty cell.
pub(super) fn cell_text(tc: &Props) -> String {
    let Some(Prop::Object(body)) = tc.get("txBody") else {
        return String::new();
    };
    let paragraphs = body.get("p").map(list).unwrap_or_default();
    let [Prop::Object(p)] = paragraphs.as_slice() else {
        return String::new();
    };
    if p.keys().any(|k| k == "fld" || k == "br" || k == "choice") {
        return String::new();
    }
    match p.get("r").map(list).as_deref() {
        Some([Prop::Object(r)]) => match r.get("t") {
            Some(Prop::String(t)) => t.clone(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}
