//! R13's candidates (`docs/design/import-restructuring.md`, R13): runs of consecutive siblings
//! placed at equal gaps, written as one absolutely placed `Box` whose children state their
//! sizes, and groups whose child frame equals their frame written as `Box group`.
//!
//! The candidates are only candidates: P2 builds the deck with them, with the deck's fonts
//! and by estimate, and keeps a `Box` only where both write what the original wrote. Every
//! length a candidate writes is an integer EMU under 2^24, which taffy's `f32` holds exactly
//! (correctness rule 1), and every child states its width and height, so no axis is left to
//! text measurement (rule 2).

use std::collections::{BTreeMap, BTreeSet};

use super::units::length;
use super::{SPREAD, resolve_references};
use typecore_registry::node::{Child, Node, Prop};

/// The longest length R13 writes: taffy's `f32` holds every integer below it.
const EXACT: i64 = 1 << 24;

/// A frame element's box in EMU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rect {
    x: i64,
    y: i64,
    w: i64,
    h: i64,
}

/// Whether a frame element is one R13 may place (M2's target): a frame of its own that is
/// neither rotated nor flipped, no text whose size measurement decides (`normAutofit`,
/// `spAutoFit`), and no table, whose columns and rows the layout writes again.
pub fn box_target(node: &Node) -> bool {
    box_target_with(node, &Styles::new())
}

/// The shared style constants an import's nodes spread (R12), by name.
pub type Styles = BTreeMap<String, BTreeMap<String, Prop>>;

/// [`box_target`] for a node that may spread shared style constants (`styles`): what the
/// constants hold counts as the node's own, as the spread evaluates to it.
pub fn box_target_with(node: &Node, styles: &Styles) -> bool {
    let resolved = with_spreads(node, styles);
    let node = &resolved;
    let frame = at(node, &["frame"])
        .or_else(|| at(node, &["spPr", "xfrm"]))
        .or_else(|| at(node, &["xfrm"]));
    let Some(Prop::Object(frame)) = frame else {
        return false;
    };
    let turned = ["rotation", "rot", "flipH", "flipV"]
        .iter()
        .any(|k| frame.contains_key(*k));
    !turned && !measured(node) && !is_table(node)
}

/// `node` with the props of the constants it spreads, its own props over them, and every
/// value that stands for a constant replaced by it.
fn with_spreads(node: &Node, styles: &Styles) -> Node {
    let mut out = node.clone();
    for v in out.props.values_mut() {
        *v = resolve_references(v, styles);
    }
    let Some(Prop::List(names)) = node.props.get(SPREAD) else {
        return out;
    };
    out.props.remove(SPREAD);
    for name in names {
        if let Prop::String(name) = name
            && let Some(style) = styles.get(name)
        {
            for (k, v) in style {
                out.props.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
    }
    out
}

fn at<'n>(node: &'n Node, path: &[&str]) -> Option<&'n Prop> {
    let (first, rest) = path.split_first()?;
    rest.iter()
        .try_fold(node.props.get(*first)?, |v, k| match v {
            Prop::Object(o) => o.get(*k),
            _ => None,
        })
}

/// Whether a node's text body (as a convenience, schema props or library residue) sizes its
/// text or its shape by measurement.
fn measured(node: &Node) -> bool {
    fn holds(value: &Prop) -> bool {
        match value {
            Prop::Object(o) => o
                .iter()
                .any(|(k, v)| k == "normAutofit" || k == "spAutoFit" || holds(v)),
            Prop::List(items) => items.iter().any(holds),
            _ => false,
        }
    }
    node.props.values().any(holds)
}

fn is_table(node: &Node) -> bool {
    node.component.contains("Table") || format!("{:?}", at(node, &["graphic"])).contains("\"tbl\"")
}

/// The components R13 places in a `Box`. A connector is left out: the layout writes a placed
/// connector's box again from the shapes it joins.
fn placeable(node: &Node, library: &dyn Fn(&str) -> Option<&'static str>) -> bool {
    let shape_like = |c: &str| matches!(c, "Shape" | "Picture");
    shape_like(&node.component) || library(&node.component).is_some_and(shape_like)
}

/// A length prop in EMU, when it is an integer R13 can write exactly.
fn emu(value: &Prop) -> Option<i64> {
    let v = match value {
        Prop::Number(n) => *n,
        Prop::String(s) => typecore_units::authored::length_emu(s)?,
        _ => return None,
    };
    (v.fract() == 0.0 && (0.0..EXACT as f64).contains(&v)).then_some(v as i64)
}

/// The box of a node R13 may place: its `frame`, without rotation or flips.
fn rect(
    node: &Node,
    library: &dyn Fn(&str) -> Option<&'static str>,
    styles: &Styles,
) -> Option<Rect> {
    if node.key.is_none() || !placeable(node, library) || !box_target_with(node, styles) {
        return None;
    }
    let Some(Prop::Object(frame)) = node.props.get("frame") else {
        return None;
    };
    if frame.len() != 4 {
        return None;
    }
    Some(Rect {
        x: emu(frame.get("x")?)?,
        y: emu(frame.get("y")?)?,
        w: emu(frame.get("width")?)?,
        h: emu(frame.get("height")?)?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    Row,
    Column,
}

/// A run of consecutive siblings R13 tries as one `Box`: the indexes of its members among
/// the part's children, in rows of equal length (one row unless it is a grid).
#[derive(Debug, Clone)]
struct Run {
    rows: Vec<Vec<usize>>,
    axis: Axis,
}

/// One `Box` R13 proposed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposed {
    /// The keys of the elements it places: a run's members, or a group's children and the
    /// group.
    pub members: Vec<String>,
    /// The key its run is known by across proposals: its first member's, or the group's.
    pub run: String,
    /// How many of the run's forms were refused before this one.
    pub form: usize,
    /// How many forms the run has.
    pub forms: usize,
}

/// What R13 proposed for a part: the part with its `Box`es, and each `Box` by its key.
#[derive(Debug, Clone, Default)]
pub struct Placed {
    pub part: Option<Node>,
    pub boxes: BTreeMap<String, Proposed>,
}

/// The part `part` with R13's candidates in place, or `None` in [`Placed::part`] when it has
/// none. A member whose key is in `skip` stands outside every run; `forms` gives, by a run's
/// first member key, how many of its forms P2 refused, and the run takes the next one (a
/// grid that has none left is tried row by row). `library` names what a library component
/// expands to.
pub fn place_boxes(
    part: &Node,
    skip: &BTreeSet<String>,
    forms: &BTreeMap<String, usize>,
    library: &dyn Fn(&str) -> Option<&'static str>,
) -> Placed {
    place_boxes_with(part, skip, forms, library, &Styles::new())
}

/// [`place_boxes`] for a part whose elements may spread shared style constants (`styles`),
/// which [`box_target_with`] reads with each element's own props.
pub fn place_boxes_with(
    part: &Node,
    skip: &BTreeSet<String>,
    forms: &BTreeMap<String, usize>,
    library: &dyn Fn(&str) -> Option<&'static str>,
    styles: &Styles,
) -> Placed {
    let children = &part.children;
    let rect_of = |i: usize| -> Option<Rect> {
        let Some(Child::Node(n)) = children.get(i) else {
            return None;
        };
        if n.key.as_ref().is_some_and(|k| skip.contains(k)) {
            return None;
        }
        rect(n, library, styles)
    };
    let key_of = |i: usize| -> String {
        match &children[i] {
            Child::Node(n) => n.key.clone().unwrap_or_default(),
            Child::Text(_) => String::new(),
        }
    };
    let mut runs: Vec<Run> = Vec::new();
    let mut i = 0;
    while i < children.len() {
        let Some(run) = run_at(children.len(), i, &rect_of) else {
            i += 1;
            continue;
        };
        i = *run.last().expect("a run has members") + 1;
        runs.push(Run {
            axis: axis_of(&rect_of, &run),
            rows: vec![run],
        });
    }
    let runs = grids(runs, &rect_of);
    let mut taken: BTreeSet<String> = children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => n.key.clone(),
            Child::Text(_) => None,
        })
        .collect();
    let mut out = part.clone();
    let mut placed = Placed::default();
    // Runs are put in from the last, so the indexes of the earlier ones still hold.
    let mut plans: Vec<(usize, usize, Node, Proposed)> = Vec::new();
    for run in runs {
        let first = key_of(run.rows[0][0]);
        let refused = forms.get(&first).copied().unwrap_or(0);
        let rows: Vec<Run> = if run.rows.len() > 1 && refused >= 1 {
            run.rows
                .iter()
                .map(|r| Run {
                    rows: vec![r.clone()],
                    axis: Axis::Row,
                })
                .collect()
        } else {
            vec![run]
        };
        for run in rows {
            let first = key_of(run.rows[0][0]);
            let refused = forms.get(&first).copied().unwrap_or(0);
            let rects: Vec<Vec<Rect>> = run
                .rows
                .iter()
                .map(|r| r.iter().filter_map(|&i| rect_of(i)).collect())
                .collect();
            let Some((container, sizes, count)) = box_form(&rects, run.axis, refused) else {
                continue;
            };
            let key = unique(&format!("box-{first}"), &mut taken);
            let members: Vec<usize> = run.rows.concat();
            let mut node = Node::new("Box");
            node.key = Some(key.clone());
            node.props = container;
            for (&i, size) in members.iter().zip(sizes) {
                let Child::Node(n) = &children[i] else {
                    continue;
                };
                let mut child = n.clone();
                child.props.remove("frame");
                child.props.extend(size);
                node.children.push(Child::Node(child));
            }
            let proposed = Proposed {
                members: members.iter().map(|&i| key_of(i)).collect(),
                run: first,
                form: refused,
                forms: count,
            };
            let start = members[0];
            let end = *members.last().expect("a run has members");
            plans.push((start, end, node, proposed));
        }
    }
    plans.sort_by_key(|(start, ..)| std::cmp::Reverse(*start));
    for (start, end, node, proposed) in plans {
        placed
            .boxes
            .insert(node.key.clone().unwrap_or_default(), proposed);
        out.children.splice(start..=end, [Child::from(node)]);
    }
    groups(
        &mut out,
        skip,
        forms,
        library,
        styles,
        &mut taken,
        &mut placed,
    );
    if !placed.boxes.is_empty() {
        placed.part = Some(out);
    }
    placed
}

/// The longest run of two siblings or more starting at `start`: consecutive placeable
/// elements on one line (the same top for a row, the same left for a column) at one gap.
fn run_at(len: usize, start: usize, rect_of: &dyn Fn(usize) -> Option<Rect>) -> Option<Vec<usize>> {
    let a = rect_of(start)?;
    let b = rect_of(start + 1)?;
    let (axis, gap) = if a.y == b.y && b.x >= a.x + a.w {
        (Axis::Row, b.x - a.x - a.w)
    } else if a.x == b.x && b.y >= a.y + a.h {
        (Axis::Column, b.y - a.y - a.h)
    } else {
        return None;
    };
    let mut run = vec![start, start + 1];
    let mut last = b;
    let mut next = start + 2;
    while next < len {
        let Some(c) = rect_of(next) else { break };
        let follows = match axis {
            Axis::Row => c.y == a.y && c.x - last.x - last.w == gap,
            Axis::Column => c.x == a.x && c.y - last.y - last.h == gap,
        };
        if !follows {
            break;
        }
        run.push(next);
        last = c;
        next += 1;
    }
    Some(run)
}

fn axis_of(rect_of: &dyn Fn(usize) -> Option<Rect>, run: &[usize]) -> Axis {
    match (rect_of(run[0]), rect_of(run[1])) {
        (Some(a), Some(b)) if a.y == b.y => Axis::Row,
        _ => Axis::Column,
    }
}

/// Consecutive rows of equal elements that share their columns, at one gap between rows,
/// joined into one grid run.
fn grids(runs: Vec<Run>, rect_of: &dyn Fn(usize) -> Option<Rect>) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for run in runs {
        if let Some(prev) = out.last_mut()
            && joins(prev, &run, rect_of)
        {
            prev.rows.push(run.rows[0].clone());
            continue;
        }
        out.push(run);
    }
    out
}

fn joins(grid: &Run, row: &Run, rect_of: &dyn Fn(usize) -> Option<Rect>) -> bool {
    if grid.axis != Axis::Row || row.axis != Axis::Row || row.rows.len() != 1 {
        return false;
    }
    let rects = |r: &[usize]| -> Vec<Rect> { r.iter().filter_map(|&i| rect_of(i)).collect() };
    let last_row = grid.rows.last().expect("a run has a row");
    let (above, below) = (rects(last_row), rects(&row.rows[0]));
    // The row follows the last one directly in the shape tree.
    if row.rows[0][0] != last_row.last().expect("a row has members") + 1 {
        return false;
    }
    let first = above[0];
    let same = |r: &Rect| r.w == first.w && r.h == first.h;
    if above.len() != below.len() || !above.iter().chain(&below).all(same) {
        return false;
    }
    if above.iter().zip(&below).any(|(a, b)| a.x != b.x) {
        return false;
    }
    let gap = below[0].y - above[0].y - first.h;
    if gap < 0 {
        return false;
    }
    match grid.rows.len() {
        1 => true,
        _ => {
            let two = rects(&grid.rows[grid.rows.len() - 2]);
            above[0].y - two[0].y - first.h == gap
        }
    }
}

type Props = BTreeMap<String, Prop>;

fn text(s: String) -> Prop {
    Prop::String(s)
}

/// The `Box` that places `rows` (one row, or the rows of a grid) and the item props each
/// member takes, in the form after `refused` refused ones (a same-track grid, a flex line of
/// growing children, a flex line of stated sizes), with how many forms the run has. `None`
/// once every form is refused.
fn box_form(rows: &[Vec<Rect>], axis: Axis, refused: usize) -> Option<(Props, Vec<Props>, usize)> {
    let all: Vec<Rect> = rows.concat();
    let left = all.iter().map(|r| r.x).min()?;
    let top = all.iter().map(|r| r.y).min()?;
    let right = all.iter().map(|r| r.x + r.w).max()?;
    let bottom = all.iter().map(|r| r.y + r.h).max()?;
    let first = all[0];
    let equal = all.iter().all(|r| r.w == first.w && r.h == first.h);
    let line = &rows[0];
    let gap = match axis {
        Axis::Row => line.get(1).map_or(0, |b| b.x - line[0].x - line[0].w),
        Axis::Column => line.get(1).map_or(0, |b| b.y - line[0].y - line[0].h),
    };
    let row_gap = rows.get(1).map_or(0, |r| r[0].y - rows[0][0].y - first.h);
    let mut container = Props::new();
    container.insert("position".into(), text("absolute".into()));
    container.insert(
        "inset".into(),
        text(format!("{} auto auto {}", length(top), length(left))),
    );
    container.insert("width".into(), text(length(right - left)));
    container.insert("height".into(), text(length(bottom - top)));
    let sized = |r: &Rect| -> Props {
        Props::from([
            ("width".to_string(), text(length(r.w))),
            ("height".to_string(), text(length(r.h))),
        ])
    };
    let mut forms: Vec<(Props, Vec<Props>)> = Vec::new();
    // 1. The same-track grid.
    if equal {
        let mut c = container.clone();
        c.insert("display".into(), text("grid".into()));
        let tracks = format!("repeat({}, 1fr)", line.len());
        match axis {
            Axis::Row => {
                c.insert("gridTemplateColumns".into(), text(tracks));
                if rows.len() > 1 {
                    c.insert(
                        "gridTemplateRows".into(),
                        text(format!("repeat({}, 1fr)", rows.len())),
                    );
                }
            }
            Axis::Column => {
                c.insert("gridTemplateRows".into(), text(tracks));
            }
        }
        // A grid of one line has no gap across it, so one value states the gap along it.
        let (row_gap, column_gap) = match axis {
            Axis::Row if rows.len() > 1 => (row_gap, gap),
            _ => (gap, gap),
        };
        if row_gap != 0 || column_gap != 0 {
            c.insert(
                "gap".into(),
                text(if row_gap == column_gap {
                    length(row_gap)
                } else {
                    format!("{} {}", length(row_gap), length(column_gap))
                }),
            );
        }
        forms.push((c, all.iter().map(sized).collect()));
    }
    if rows.len() == 1 {
        let mut c = container.clone();
        if axis == Axis::Column {
            c.insert("flexDirection".into(), text("column".into()));
        }
        if gap != 0 {
            c.insert("gap".into(), text(length(gap)));
        }
        // 2. A flex line of equal children growing from nothing.
        if equal {
            let cross = match axis {
                Axis::Row => "height",
                Axis::Column => "width",
            };
            let grown = all
                .iter()
                .map(|r| {
                    let size = if axis == Axis::Row { r.h } else { r.w };
                    Props::from([
                        ("flexGrow".to_string(), Prop::Number(1.0)),
                        ("flexBasis".to_string(), text("0".into())),
                        (cross.to_string(), text(length(size))),
                    ])
                })
                .collect();
            forms.push((c.clone(), grown));
        }
        // 3. A flex line of stated sizes, exact by rule 1.
        forms.push((c, all.iter().map(sized).collect()));
    }
    let count = forms.len();
    let (container, sizes) = forms.into_iter().nth(refused)?;
    Some((container, sizes, count))
}

/// A run of consecutive siblings the layout cleanup item places in one `Box`
/// (`docs/design/deck-inputs.md`, 「가져오기 정리 항목」): placed on one line at gaps that differ
/// within a tolerance, which R13 leaves where it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct NearBox {
    /// The indexes of its members among the part's children.
    pub members: Vec<usize>,
    /// The members' keys, in order.
    pub keys: Vec<String>,
    /// The `Box` that places them at one gap, each member with its own size and no frame.
    pub node: Node,
    /// The farthest a member moves, in EMU.
    pub moved: i64,
}

/// The runs of `part`'s children the layout cleanup item places: two consecutive placeable
/// siblings or more on one line (their tops, or their lefts, within `tolerance` EMU of the
/// first's) at gaps within `tolerance` of the first gap, each written as an absolutely placed
/// `Box` at the run's median gap whose children state their own sizes (R13's third form), with
/// how far that moves the member it moves most. `library` names what a library component
/// expands to; a sibling `movable` refuses breaks the run.
pub fn near_boxes(
    part: &Node,
    tolerance: i64,
    library: &dyn Fn(&str) -> Option<&'static str>,
    movable: &dyn Fn(&Node) -> bool,
) -> Vec<NearBox> {
    let children = &part.children;
    let styles = Styles::new();
    let rect_of = |i: usize| -> Option<Rect> {
        match children.get(i) {
            Some(Child::Node(n)) if movable(n) => rect(n, library, &styles),
            _ => None,
        }
    };
    let mut taken: BTreeSet<String> = children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => n.key.clone(),
            Child::Text(_) => None,
        })
        .collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < children.len() {
        let Some((members, axis)) = near_run_at(children.len(), i, tolerance, &rect_of) else {
            i += 1;
            continue;
        };
        i = *members.last().expect("a run has members") + 1;
        let rects: Vec<Rect> = members.iter().filter_map(|&m| rect_of(m)).collect();
        let keys: Vec<String> = members
            .iter()
            .filter_map(|&m| match &children[m] {
                Child::Node(n) => n.key.clone(),
                Child::Text(_) => None,
            })
            .collect();
        let mut gaps: Vec<i64> = rects
            .windows(2)
            .map(|w| match axis {
                Axis::Row => w[1].x - w[0].x - w[0].w,
                Axis::Column => w[1].y - w[0].y - w[0].h,
            })
            .collect();
        gaps.sort_unstable();
        let gap = gaps[(gaps.len() - 1) / 2];
        let left = rects.iter().map(|r| r.x).min().unwrap_or(0);
        let top = rects.iter().map(|r| r.y).min().unwrap_or(0);
        let (mut main, mut moved) = (
            match axis {
                Axis::Row => rects[0].x,
                Axis::Column => rects[0].y,
            },
            0,
        );
        let mut boxed = Node::new("Box");
        boxed.key = Some(unique(&format!("box-{}", keys[0]), &mut taken));
        for (&m, r) in members.iter().zip(&rects) {
            let (x, y) = match axis {
                Axis::Row => (main, top),
                Axis::Column => (left, main),
            };
            moved = moved.max((x - r.x).abs()).max((y - r.y).abs());
            main += gap
                + match axis {
                    Axis::Row => r.w,
                    Axis::Column => r.h,
                };
            if let Child::Node(n) = &children[m] {
                let mut child = n.clone();
                child.props.remove("frame");
                child.props.insert("width".into(), text(length(r.w)));
                child.props.insert("height".into(), text(length(r.h)));
                boxed.children.push(Child::Node(child));
            }
        }
        let (width, height) = match axis {
            Axis::Row => (
                main - gap - left,
                rects.iter().map(|r| r.h).max().unwrap_or(0),
            ),
            Axis::Column => (
                rects.iter().map(|r| r.w).max().unwrap_or(0),
                main - gap - top,
            ),
        };
        let props = &mut boxed.props;
        props.insert("position".into(), text("absolute".into()));
        props.insert(
            "inset".into(),
            text(format!("{} auto auto {}", length(top), length(left))),
        );
        props.insert("width".into(), text(length(width)));
        props.insert("height".into(), text(length(height)));
        if axis == Axis::Column {
            props.insert("flexDirection".into(), text("column".into()));
        }
        if gap != 0 {
            props.insert("gap".into(), text(length(gap)));
        }
        out.push(NearBox {
            members,
            keys,
            node: boxed,
            moved,
        });
    }
    out
}

/// The longest run of two siblings or more starting at `start` whose tops (a row) or lefts (a
/// column) are within `tolerance` of the first's and whose gaps are within `tolerance` of the
/// first gap, none negative.
fn near_run_at(
    len: usize,
    start: usize,
    tolerance: i64,
    rect_of: &dyn Fn(usize) -> Option<Rect>,
) -> Option<(Vec<usize>, Axis)> {
    let a = rect_of(start)?;
    let b = rect_of(start + 1)?;
    let near = |p: i64, q: i64| (p - q).abs() <= tolerance;
    let (axis, gap) = if near(a.y, b.y) && b.x >= a.x + a.w {
        (Axis::Row, b.x - a.x - a.w)
    } else if near(a.x, b.x) && b.y >= a.y + a.h {
        (Axis::Column, b.y - a.y - a.h)
    } else {
        return None;
    };
    let mut run = vec![start, start + 1];
    let mut last = b;
    let mut next = start + 2;
    while next < len {
        let Some(c) = rect_of(next) else { break };
        let follows = match axis {
            Axis::Row => {
                let g = c.x - last.x - last.w;
                near(c.y, a.y) && g >= 0 && near(g, gap)
            }
            Axis::Column => {
                let g = c.y - last.y - last.h;
                near(c.x, a.x) && g >= 0 && near(g, gap)
            }
        };
        if !follows {
            break;
        }
        run.push(next);
        last = c;
        next += 1;
    }
    Some((run, axis))
}

/// `stem`, or `stem-2`, `stem-3`, the first not in `taken`, which it joins.
fn unique(stem: &str, taken: &mut BTreeSet<String>) -> String {
    let mut key = stem.to_string();
    let mut n = 2;
    while taken.contains(&key) {
        key = format!("{stem}-{n}");
        n += 1;
    }
    taken.insert(key.clone());
    key
}

/// Groups of `part` written as `Box group`: a group with no props but its frame (its child
/// frame the same, which R2 folds into `frame`), whose frame is the rectangle around its
/// children, each child placed at its offset in it.
fn groups(
    part: &mut Node,
    skip: &BTreeSet<String>,
    forms: &BTreeMap<String, usize>,
    library: &dyn Fn(&str) -> Option<&'static str>,
    styles: &Styles,
    taken: &mut BTreeSet<String>,
    placed: &mut Placed,
) {
    for child in &mut part.children {
        let Child::Node(group) = child else { continue };
        let refused = group
            .key
            .as_ref()
            .is_some_and(|k| skip.contains(k) || forms.get(k).is_some_and(|n| *n > 0));
        if group.component != "Group" || refused {
            continue;
        }
        let Some(boxed) = group_box(group, library, styles, taken) else {
            continue;
        };
        let run = group.key.clone().unwrap_or_default();
        placed.boxes.insert(
            boxed.key.clone().unwrap_or_default(),
            Proposed {
                members: boxed
                    .children
                    .iter()
                    .filter_map(|c| match c {
                        Child::Node(n) => n.key.clone(),
                        Child::Text(_) => None,
                    })
                    .chain(group.key.clone())
                    .collect(),
                run,
                form: 0,
                forms: 1,
            },
        );
        *group = boxed.into();
    }
}

fn group_box(
    group: &Node,
    library: &dyn Fn(&str) -> Option<&'static str>,
    styles: &Styles,
    taken: &mut BTreeSet<String>,
) -> Option<Node> {
    let Some(Prop::Object(frame)) = group.props.get("frame") else {
        return None;
    };
    // A `Box` states nothing but its place: a group with a name, a fill or effects of its
    // own stays a group.
    let plain = group.props.iter().all(|(k, v)| match k.as_str() {
        "frame" => true,
        "name" => *v == Prop::String(String::new()),
        _ => false,
    });
    if !plain || frame.len() != 4 {
        return None;
    }
    let outer = Rect {
        x: emu(frame.get("x")?)?,
        y: emu(frame.get("y")?)?,
        w: emu(frame.get("width")?)?,
        h: emu(frame.get("height")?)?,
    };
    let mut rects = Vec::new();
    for child in &group.children {
        let Child::Node(n) = child else { return None };
        rects.push((n, rect(n, library, styles)?));
    }
    let first = rects.first()?.1;
    let around = rects.iter().fold(first, |a, (_, r)| {
        let x = a.x.min(r.x);
        let y = a.y.min(r.y);
        Rect {
            x,
            y,
            w: (a.x + a.w).max(r.x + r.w) - x,
            h: (a.y + a.h).max(r.y + r.h) - y,
        }
    });
    if around != outer {
        return None;
    }
    let mut node = Node::new("Box");
    node.key = Some(unique(
        &format!("box-{}", group.key.clone().unwrap_or_default()),
        taken,
    ));
    node.props = Props::from([
        ("group".to_string(), Prop::Bool(true)),
        ("position".to_string(), text("absolute".into())),
        (
            "inset".to_string(),
            text(format!("{} auto auto {}", length(outer.y), length(outer.x))),
        ),
        ("width".to_string(), text(length(outer.w))),
        ("height".to_string(), text(length(outer.h))),
    ]);
    for (n, r) in rects {
        let mut child = n.clone();
        child.props.remove("frame");
        child
            .props
            .insert("position".into(), text("absolute".into()));
        child.props.insert(
            "inset".into(),
            text(format!(
                "{} auto auto {}",
                length(r.y - outer.y),
                length(r.x - outer.x)
            )),
        );
        child.props.insert("width".into(), text(length(r.w)));
        child.props.insert("height".into(), text(length(r.h)));
        node.children.push(Child::Node(child));
    }
    Some(node)
}
