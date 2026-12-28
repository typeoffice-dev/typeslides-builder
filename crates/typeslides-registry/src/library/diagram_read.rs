//! The relationship diagrams run backwards: a stretch of a slide's shapes read as the call of
//! the diagram that would draw them (`docs/design/deck-inputs.md`, 「가져오기 정리 항목」).
//!
//! A reader gives a call and never says that it draws the shapes: its caller builds the call and
//! compares. So a reader asks for what tells the diagram apart (the presets in their order, equal
//! sizes, one line) within a tolerance, and takes every value of the call from the shapes.
//!
//! The diagrams whose shapes take their size from their text (`hierarchy`, `lanes` with named
//! steps, `quadrant` with axes) are read by none: where those shapes stand is known only once
//! their text is measured.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use super::diagram::{CHEVRON_ADJUST, venn_centres};
use super::{num, obj, text};
use crate::restructure::units::length;
use typecore_registry::node::Prop;

/// Where a shape stands on its slide, in EMU.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitFrame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl UnitFrame {
    fn centre(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    fn corner(&self) -> (f64, f64) {
        (self.x, self.y)
    }
}

/// The top left corner of the square of `side` about `centre`.
fn corner_about(centre: (f64, f64), side: f64) -> (f64, f64) {
    (centre.0 - side / 2.0, centre.1 - side / 2.0)
}

/// One shape of a slide as a diagram's reader takes it.
#[derive(Debug, Clone, PartialEq)]
pub struct DiagramUnit {
    /// The preset geometry it is drawn with.
    pub preset: String,
    /// The preset's one adjust value, where the shape states it.
    pub adjust: Option<f64>,
    pub frame: UnitFrame,
    pub text: String,
    /// The fill, the text's color and its size as the shape's props write them.
    pub fill: Option<Prop>,
    pub color: Option<Prop>,
    pub size: Option<Prop>,
}

/// A diagram read from the first units of a stretch.
#[derive(Debug, Clone, PartialEq)]
pub struct DiagramRead {
    /// The registry expansion that draws it.
    pub expansion: &'static str,
    /// How many units it takes.
    pub units: usize,
    /// The call's roles and settings, those of its look last ([`LOOK`]), and the sides of its
    /// box the diagram fills: `width`, `height`. Along any other side its settings make its size.
    pub props: BTreeMap<String, Prop>,
    /// Where the top left corner of the call stands on its slide, in EMU.
    pub corner: (f64, f64),
}

impl DiagramRead {
    /// The props that place the call at its corner, as an item of the slide's layout out of the
    /// flow; each length settled ([`settled`]).
    pub fn placed(&self) -> [(String, Prop); 2] {
        let side = |v: f64| length(settled(v).round_ties_even() as i64);
        let (x, y) = self.corner;
        let inset = format!("{} auto auto {}", side(y), side(x));
        [
            ("position".to_string(), text("absolute")),
            ("inset".to_string(), text(&inset)),
        ]
    }
}

/// The settings a diagram draws its text by, which its expansion chooses where a call has none.
pub const LOOK: [&str; 2] = ["color", "textSize"];

type Reader = fn(&[DiagramUnit], f64) -> Option<DiagramRead>;

/// The readers, one that asks for more before one that would take part of the same shapes.
const READERS: [Reader; 7] = [
    hub_spoke,
    cycle,
    venn,
    chevron_steps,
    tapered_stack,
    quadrant,
    lanes,
];

/// The diagrams `units` begin with, each reader's own; shapes are held equal and in line within
/// `tolerance` EMU.
pub fn read_diagrams(units: &[DiagramUnit], tolerance: f64) -> Vec<DiagramRead> {
    READERS
        .iter()
        .filter_map(|read| read(units, tolerance))
        .collect()
}

/// `props` with `fill`, `color` and `textSize` as `unit` has them; the fill left out where it is
/// the one a call without it draws.
fn with_look(
    props: impl IntoIterator<Item = (&'static str, Prop)>,
    unit: &DiagramUnit,
    filled: bool,
) -> BTreeMap<String, Prop> {
    let mut props: BTreeMap<String, Prop> =
        props.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let fill = unit.fill.as_ref().filter(|_| filled);
    if let Some(fill) = fill.filter(|fill| **fill != obj([("scheme", text("accent1"))])) {
        props.insert("fill".to_string(), fill.clone());
    }
    for (name, value) in LOOK.into_iter().zip([&unit.color, &unit.size]) {
        if let Some(value) = value {
            props.insert(name.to_string(), value.clone());
        }
    }
    props
}

fn labels<'u>(units: impl IntoIterator<Item = &'u DiagramUnit>) -> Prop {
    let texts = units.into_iter().map(|unit| text(&unit.text));
    Prop::List(texts.collect())
}

/// `v` as a length: the one within two EMU that a unit writes in hundredths, since a length worked
/// out of rounded frames is off by the rounding; else `v` in whole EMU.
fn settled(v: f64) -> f64 {
    let whole = v.round_ties_even();
    let near = [0.0, 1.0, -1.0, 2.0, -2.0].map(|by| whole + by);
    let written = |v: &f64| !length(*v as i64).ends_with("emu");
    near.into_iter().find(written).unwrap_or(whole)
}

fn long(v: f64) -> Prop {
    text(&length(v.round_ties_even() as i64))
}

/// How many of `units` from the first are of `preset`.
fn leading(units: &[DiagramUnit], preset: &str) -> usize {
    units.iter().take_while(|u| u.preset == preset).count()
}

/// Whether `units` are all as large as the first.
fn equal_sizes(units: &[DiagramUnit], tolerance: f64) -> bool {
    let Some(first) = units.first().map(|u| u.frame) else {
        return false;
    };
    units.iter().all(|u| {
        (u.frame.w - first.w).abs() <= tolerance && (u.frame.h - first.h).abs() <= tolerance
    })
}

fn is_round(unit: &DiagramUnit, tolerance: f64) -> bool {
    unit.preset == "ellipse" && (unit.frame.w - unit.frame.h).abs() <= tolerance
}

fn apart(a: (f64, f64), b: (f64, f64)) -> f64 {
    libm::hypot(a.0 - b.0, a.1 - b.1)
}

/// A row that begins with a home plate and goes on in chevrons, as tall and as high as it.
fn chevron_steps(units: &[DiagramUnit], tolerance: f64) -> Option<DiagramRead> {
    let first = units.first().filter(|u| u.preset == "homePlate")?;
    let in_line = |u: &&DiagramUnit| {
        u.preset == "chevron"
            && (u.frame.y - first.frame.y).abs() <= tolerance
            && (u.frame.h - first.frame.h).abs() <= tolerance
            && u.adjust.is_none_or(|adjust| adjust == CHEVRON_ADJUST)
    };
    let count = 1 + units[1..].iter().take_while(in_line).count();
    if count < 2 {
        return None;
    }
    let last = units[count - 1].frame;
    let height = settled(first.frame.h);
    let props = [
        ("items", labels(&units[..count])),
        ("stepHeight", long(height)),
        ("width", long(settled(last.x + last.w - first.frame.x))),
    ];
    Some(DiagramRead {
        expansion: "chevron_steps",
        units: count,
        props: with_look(props, first, true),
        corner: first.frame.corner(),
    })
}

/// Equal circles round a circle, the first at the top, and as many curved connectors.
fn cycle(units: &[DiagramUnit], tolerance: f64) -> Option<DiagramRead> {
    let n = leading(units, "ellipse");
    let (nodes, links) = units.split_at(n);
    let first = nodes.first().filter(|u| is_round(u, tolerance))?;
    if n < 2 || leading(links, "curvedConnector3") < n || !equal_sizes(nodes, tolerance) {
        return None;
    }
    let (top, second) = (first.frame.centre(), nodes[1].frame.centre());
    let half = libm::sin(PI / n as f64);
    let diameter = settled(apart(top, second) / half);
    let node = settled(first.frame.w);
    let mut props = vec![("items", labels(nodes)), ("diameter", long(diameter))];
    // The size a call without `nodeSize` draws.
    let chosen = (diameter * half * 0.6).min(diameter * 0.4);
    if (chosen - node).abs() > 1.0 {
        props.push(("nodeSize", long(node)));
    }
    Some(DiagramRead {
        expansion: "cycle",
        units: 2 * n,
        props: with_look(props, first, true),
        corner: corner_about((top.0, top.1 + diameter / 2.0), diameter + node),
    })
}

/// A circle, and equal circles about it, each followed by the straight connector that joins it.
fn hub_spoke(units: &[DiagramUnit], tolerance: f64) -> Option<DiagramRead> {
    let (hub, rest) = units
        .split_first()
        .filter(|(hub, _)| is_round(hub, tolerance))?;
    let spokes: Vec<&DiagramUnit> = rest
        .as_chunks::<2>()
        .0
        .iter()
        .take_while(|pair| is_round(&pair[0], tolerance) && pair[1].preset == "straightConnector1")
        .map(|pair| &pair[0])
        .collect();
    let first = *spokes.first()?;
    let centre = hub.frame.centre();
    let radius = settled(apart(centre, first.frame.centre()));
    let (node, middle) = (settled(first.frame.w), settled(hub.frame.w));
    let mut props = vec![
        ("center", text(&hub.text)),
        ("items", labels(spokes.iter().copied())),
        ("radius", long(radius)),
    ];
    // The sizes a call without them draws.
    if (radius * 0.5 - node).abs() > 1.0 {
        props.push(("nodeSize", long(node)));
    }
    if (node * 1.2 - middle).abs() > 1.0 {
        props.push(("centerSize", long(middle)));
    }
    Some(DiagramRead {
        expansion: "hub_spoke",
        units: 1 + 2 * spokes.len(),
        props: with_look(props, first, true),
        corner: corner_about(centre, 2.0 * radius + node.max(middle)),
    })
}

/// Two or three equal circles that overlap, and the label of what they share.
fn venn(units: &[DiagramUnit], tolerance: f64) -> Option<DiagramRead> {
    let n = leading(units, "ellipse");
    let circles = &units[..n];
    let first = circles.first().filter(|u| is_round(u, tolerance))?;
    if !(2..=3).contains(&n) || !equal_sizes(circles, tolerance) {
        return None;
    }
    let size = settled(first.frame.w);
    let between = (circles[n - 1].frame.x - circles[n - 2].frame.x).abs();
    // A ratio is written in hundredths.
    let overlap = ((1.0 - between / size) * 100.0).round() / 100.0;
    if !(0.0..1.0).contains(&overlap) || overlap == 0.0 {
        return None;
    }
    let mut props = vec![("items", labels(circles)), ("size", long(size))];
    if overlap != 0.3 {
        props.push(("overlap", num(overlap)));
    }
    let shared = units.get(n).filter(|u| {
        u.preset == "rect" && u.fill == Some(text("none")) && u.frame.w <= size && u.frame.h <= size
    });
    if let Some(shared) = shared {
        props.push(("shared", text(&shared.text)));
    }
    let (centres, _, _) = venn_centres(n, size, overlap);
    let (at, of) = (first.frame.centre(), centres[0]);
    Some(DiagramRead {
        expansion: "venn",
        units: n + usize::from(shared.is_some()),
        props: with_look(props, first, false),
        corner: (at.0 - of.0, at.1 - of.1),
    })
}

/// Trapezoids of one height, each standing on the next, which is wider.
fn tapered_stack(units: &[DiagramUnit], tolerance: f64) -> Option<DiagramRead> {
    let first = units.first().filter(|u| u.preset == "trapezoid")?;
    let stands = |pair: &&[DiagramUnit]| {
        let (upper, lower) = (pair[0].frame, pair[1].frame);
        pair[1].preset == "trapezoid"
            && (upper.y + upper.h - lower.y).abs() <= tolerance
            && (upper.centre().0 - lower.centre().0).abs() <= tolerance
            && (upper.h - lower.h).abs() <= tolerance
            && upper.w < lower.w
    };
    let count = 1 + units.windows(2).take_while(stands).count();
    if count < 2 {
        return None;
    }
    let base = &units[count - 1];
    let (width, height) = (settled(base.frame.w), settled(first.frame.h));
    let mut props = vec![
        ("items", labels(&units[..count])),
        ("width", long(width)),
        ("layerHeight", long(height)),
    ];
    // An adjust value is a whole share of the short side, so the taper is known to one of them.
    let short = width.min(height);
    let taper = base.adjust? * short / 100_000.0;
    let chosen = width / (2.0 * (count + 1) as f64);
    if (taper - chosen).abs() > short / 100_000.0 {
        props.push(("taper", long(settled(taper))));
    }
    Some(DiagramRead {
        expansion: "tapered_stack",
        units: count,
        props: with_look(props, first, true),
        corner: (base.frame.x, first.frame.y),
    })
}

/// Four equal rectangles in two rows of two.
fn quadrant(units: &[DiagramUnit], tolerance: f64) -> Option<DiagramRead> {
    let cells = units.get(..4)?;
    if leading(cells, "rect") < 4 || !equal_sizes(cells, tolerance) {
        return None;
    }
    let [a, b, c, d] = [0, 1, 2, 3].map(|i| cells[i].frame);
    let same = |x: f64, y: f64| (x - y).abs() <= tolerance;
    let in_rows = same(a.y, b.y) && same(c.y, d.y) && same(a.x, c.x) && same(b.x, d.x);
    if !in_rows || b.x < a.x + a.w || c.y < a.y + a.h {
        return None;
    }
    let props = [
        ("items", labels(cells)),
        ("width", long(settled(d.x + d.w - a.x))),
        ("height", long(settled(d.y + d.h - a.y))),
    ];
    Some(DiagramRead {
        expansion: "quadrant",
        units: 4,
        props: with_look(props, &cells[0], false),
        corner: a.corner(),
    })
}

/// The margin a lane's item keeps in its cell, which `lanes` writes as `0.05in`.
const LANE_ITEM_MARGIN: f64 = 45_720.0;

/// The names of lanes under each other, and rounded rectangles each in one lane's row.
fn lanes(units: &[DiagramUnit], tolerance: f64) -> Option<DiagramRead> {
    let first = units.first().filter(|u| u.preset == "rect")?.frame;
    let under = |(i, u): &(usize, &DiagramUnit)| {
        u.preset == "rect"
            && (u.frame.x - first.x).abs() <= tolerance
            && (u.frame.y - first.y - first.h * *i as f64).abs() <= tolerance
            && (u.frame.w - first.w).abs() <= tolerance
            && (u.frame.h - first.h).abs() <= tolerance
    };
    let rows = units.iter().enumerate().take_while(under).count();
    let (names, rest) = units.split_at(rows);
    let items = &rest[..leading(rest, "roundRect")];
    let item = items.first()?;
    if !equal_sizes(items, tolerance) {
        return None;
    }
    let column = item.frame.w + 2.0 * LANE_ITEM_MARGIN;
    let mut placed = Vec::new();
    let mut steps = 0;
    for item in items {
        let (x, y) = item.frame.centre();
        let step = ((x - first.x - first.w) / column).floor();
        let lane = ((y - first.y) / first.h).floor();
        if step < 0.0 || !(0.0..rows as f64).contains(&lane) {
            return None;
        }
        steps = steps.max(step as usize + 1);
        placed.push(obj([
            ("lane", num(lane)),
            ("step", num(step)),
            ("text", text(&item.text)),
        ]));
    }
    let label = settled(first.w);
    let mut props = vec![
        ("lanes", labels(names)),
        ("steps", num(steps as f64)),
        ("items", Prop::List(placed)),
        ("width", long(settled(label + column * steps as f64))),
        ("height", long(settled(first.h * rows as f64))),
    ];
    // The width a call without `laneLabelWidth` draws.
    if label != 1_371_600.0 {
        props.push(("laneLabelWidth", long(label)));
    }
    Some(DiagramRead {
        expansion: "lanes",
        units: rows + items.len(),
        props: with_look(props, item, true),
        corner: first.corner(),
    })
}
