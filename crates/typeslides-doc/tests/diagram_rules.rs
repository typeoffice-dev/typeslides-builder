//! The registration rules of the relationship diagrams hold for generated inputs: each
//! trial writes a diagram with generated units and sizes, builds and lays out the deck,
//! and measures the laid-out shapes (`docs/design/components.md`, relationship diagram
//! components): a chevron's point sits in the next one's notch, a tapered stack's sides
//! run straight, nodes stand on their circle, siblings stand equally apart, lanes share
//! their height, the cells of a quadrant are equal, the shared region's label sits at
//! its centre, and every connector ends on the sites it names.

use std::collections::BTreeMap;
use std::path::Path;

use typecore_model::geometry;
use typecore_model::schema::a;
use typeslides_doc::{DeckModel, ENTRY, build, read_folder};
use typeslides_model::schema::p;

/// How many inputs each rule is tried with.
const TRIALS: usize = 24;
/// How far a measured position may stand from the rule, in EMU: frames are whole EMU.
const SLACK: f64 = 2.0;

/// The words generated labels are made of.
const POOL: &[&str] = &[
    "Plan", "Build", "Ship", "Learn", "Grow", "Sales", "Ops", "Data", "Cost", "Root",
];

/// The distance from `a` to `b`.
fn apart(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    (dx * dx + dy * dy).sqrt()
}

/// A small deterministic generator, so a failing input comes back on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A whole number from `lo` to `hi`.
    fn int(&mut self, lo: usize, hi: usize) -> usize {
        lo + (self.next() % (hi - lo + 1) as u64) as usize
    }

    /// A number from `lo` to `hi` in hundredths.
    fn real(&mut self, lo: f64, hi: f64) -> f64 {
        let steps = ((hi - lo) * 100.0) as usize;
        lo + self.int(0, steps) as f64 / 100.0
    }

    fn words(&mut self, n: usize) -> String {
        (0..n)
            .map(|_| POOL[self.int(0, POOL.len() - 1)])
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn labels(&mut self, n: usize) -> String {
        let items: Vec<String> = (0..n)
            .map(|_| {
                let w = self.int(1, 3);
                format!("{:?}", self.words(w))
            })
            .collect();
        format!("[{}]", items.join(", "))
    }
}

/// One laid-out shape or connector of the slide.
#[derive(Debug, Clone)]
struct Placed {
    connector: bool,
    preset: String,
    adjust: BTreeMap<String, f64>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    flip_h: bool,
    flip_v: bool,
    rot: f64,
    id: i64,
    text: String,
    /// `(id, idx)` of the start and end a connector names.
    ends: Option<((i64, usize), (i64, usize))>,
}

fn frame(xfrm: Option<&a::Transform2D>) -> (f64, f64, f64, f64, bool, bool, f64) {
    let Some(x) = xfrm else {
        return (0.0, 0.0, 0.0, 0.0, false, false, 0.0);
    };
    let off = x.off.as_deref();
    let ext = x.ext.as_deref();
    (
        off.and_then(|o| o.x).map_or(0.0, |v| v.0 as f64),
        off.and_then(|o| o.y).map_or(0.0, |v| v.0 as f64),
        ext.and_then(|e| e.cx).map_or(0.0, |v| v.0 as f64),
        ext.and_then(|e| e.cy).map_or(0.0, |v| v.0 as f64),
        x.flip_h.unwrap_or(false),
        x.flip_v.unwrap_or(false),
        x.rot.map_or(0.0, |r| r.0 as f64),
    )
}

fn shape_text(body: Option<&a::TextBody>) -> String {
    let mut out = String::new();
    for p in body.map(|b| b.p.as_slice()).unwrap_or_default() {
        for r in &p.choice {
            if let a::TextParagraphChoiceChoice::R(r) = r {
                out.push_str(r.t.as_deref().unwrap_or_default());
            }
        }
    }
    out
}

fn collect(tree: &p::GroupShape, out: &mut Vec<Placed>) {
    for entry in &tree.choice {
        match entry {
            p::GroupShapeChoiceChoice::Sp(s) => {
                let sp_pr = s.sp_pr.as_deref().unwrap();
                let (x, y, w, h, flip_h, flip_v, rot) = frame(sp_pr.xfrm.as_deref());
                let (def, adjust) = geometry::of_shape(sp_pr)
                    .unwrap_or_else(|| (geometry::preset("rect").unwrap(), BTreeMap::new()));
                out.push(Placed {
                    connector: false,
                    preset: def.name,
                    adjust,
                    x,
                    y,
                    w,
                    h,
                    flip_h,
                    flip_v,
                    rot,
                    id: s
                        .nv_sp_pr
                        .as_deref()
                        .and_then(|n| n.c_nv_pr.as_deref())
                        .and_then(|c| c.id)
                        .unwrap(),
                    text: shape_text(s.tx_body.as_deref()),
                    ends: None,
                });
            }
            p::GroupShapeChoiceChoice::CxnSp(c) => {
                let sp_pr = c.sp_pr.as_deref().unwrap();
                let (x, y, w, h, flip_h, flip_v, rot) = frame(sp_pr.xfrm.as_deref());
                let nv = c.nv_cxn_sp_pr.as_deref().unwrap();
                let cx = nv.c_nv_cxn_sp_pr.as_deref().unwrap();
                let end = |e: Option<&a::Connection>| {
                    let e = e.unwrap();
                    (e.id.unwrap(), e.idx.unwrap() as usize)
                };
                out.push(Placed {
                    connector: true,
                    preset: String::new(),
                    adjust: BTreeMap::new(),
                    x,
                    y,
                    w,
                    h,
                    flip_h,
                    flip_v,
                    rot,
                    id: nv.c_nv_pr.as_deref().and_then(|c| c.id).unwrap(),
                    text: String::new(),
                    ends: Some((end(cx.st_cxn.as_deref()), end(cx.end_cxn.as_deref()))),
                });
            }
            p::GroupShapeChoiceChoice::GrpSp(g) => collect(g, out),
            _ => {}
        }
    }
}

/// The quarterly deck with `body` on its summary slide, built and laid out; the shapes of
/// that slide.
fn laid_out(body: &str, imports: &str) -> Vec<Placed> {
    let mut files =
        read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/decks/quarterly"))
            .unwrap();
    let slide = format!(
        "import {{ Slide, {imports} }} from \"@typeslides/components\";\n\
         export default function Summary() {{\n  return (\n    <Slide layout=\"title-content\" key=\"summary\">\n      {body}\n    </Slide>\n  );\n}}\n"
    );
    files.insert("slides/summary.tsx".into(), slide.into_bytes());
    let built = build(&files, ENTRY, None).unwrap_or_else(|e| panic!("{e}\n{body}"));
    let deck_model = DeckModel::of(&built);
    for slide in &deck_model.deck.slides {
        let tree = slide
            .slide
            .c_sld
            .as_deref()
            .and_then(|c| c.sp_tree.as_deref())
            .unwrap();
        let mut out = Vec::new();
        collect(tree, &mut out);
        // Only the summary slide holds the generated words.
        if out.iter().any(|s| POOL.iter().any(|w| s.text.contains(w))) {
            return out;
        }
    }
    panic!("no slide holds the diagram:\n{body}");
}

/// A site of a placed shape, on the slide.
fn site(shape: &Placed, idx: usize) -> (f64, f64) {
    let def = geometry::preset(&shape.preset).unwrap();
    let s = def.connection_sites(shape.w, shape.h, &shape.adjust)[idx];
    turned(shape, s.x, s.y)
}

/// A point of a box's own coordinates, on the slide: flipped, then turned about the centre.
fn turned(b: &Placed, px: f64, py: f64) -> (f64, f64) {
    let mut x = if b.flip_h { b.w - px } else { px };
    let mut y = if b.flip_v { b.h - py } else { py };
    let quarter = 5_400_000.0;
    let turns = (b.rot / quarter).round() as i64 % 4;
    let (rx, ry) = (x - b.w / 2.0, y - b.h / 2.0);
    let (rx, ry) = match turns {
        1 => (-ry, rx),
        2 => (-rx, -ry),
        3 => (ry, -rx),
        _ => (rx, ry),
    };
    x = b.w / 2.0 + rx;
    y = b.h / 2.0 + ry;
    (b.x + x, b.y + y)
}

fn near(a: f64, b: f64, what: &str, input: &str) {
    assert!((a - b).abs() <= SLACK, "{what}: {a} against {b}\n{input}");
}

/// Every connector of `shapes` starts and ends on the sites it names.
fn connectors_end_on_their_sites(shapes: &[Placed], input: &str) -> usize {
    let by_id: BTreeMap<i64, &Placed> = shapes.iter().map(|s| (s.id, s)).collect();
    let mut count = 0;
    for c in shapes.iter().filter(|s| s.connector) {
        let ((sid, sidx), (eid, eidx)) = c.ends.unwrap();
        let start = site(by_id[&sid], sidx);
        let end = site(by_id[&eid], eidx);
        let (a, b) = (turned(c, 0.0, 0.0), turned(c, c.w, c.h));
        near(a.0, start.0, "connector start x", input);
        near(a.1, start.1, "connector start y", input);
        near(b.0, end.0, "connector end x", input);
        near(b.1, end.1, "connector end y", input);
        count += 1;
    }
    count
}

fn units<'s>(shapes: &'s [Placed], preset: &[&str]) -> Vec<&'s Placed> {
    shapes
        .iter()
        .filter(|s| !s.connector && preset.contains(&s.preset.as_str()))
        .collect()
}

const AT: &str = r#"position="absolute" inset="4cm auto auto 1cm""#;

#[test]
fn a_chevrons_point_sits_in_the_next_ones_notch() {
    let mut rng = Rng(0x5eed_0001);
    for _ in 0..TRIALS {
        let n = rng.int(1, 6);
        let height = rng.real(0.5, 2.5);
        let width = rng.real(10.0, 30.0);
        let input = format!(
            "<ChevronSteps key=\"steps\" {AT} width=\"{width}cm\" stepHeight=\"{height}cm\" items={{{}}} />",
            rng.labels(n)
        );
        let shapes = laid_out(&input, "ChevronSteps");
        let steps = units(&shapes, &["homePlate", "chevron"]);
        assert_eq!(steps.len(), n, "{input}");
        assert_eq!(steps[0].preset, "homePlate");
        for pair in steps.windows(2) {
            let (prev, next) = (pair[0], pair[1]);
            assert!(
                next.w >= next.h - SLACK,
                "the short side is the height: {input}"
            );
            let depth = next.w.min(next.h) * next.adjust["adj"] / 100_000.0;
            near(
                prev.x + prev.w - depth,
                next.x,
                "the point in the notch",
                &input,
            );
            near(prev.y, next.y, "the steps share a row", &input);
        }
    }
}

#[test]
fn a_tapered_stacks_sides_run_straight() {
    let mut rng = Rng(0x5eed_0002);
    for _ in 0..TRIALS {
        let n = rng.int(1, 6);
        let width = rng.real(8.0, 20.0);
        let layer = rng.real(0.8, 2.0);
        let taper = if rng.int(0, 1) == 0 {
            String::new()
        } else {
            format!(
                " taper=\"{}cm\"",
                rng.real(0.1, width / (2.0 * n as f64) - 0.05)
            )
        };
        let input = format!(
            "<TaperedStack key=\"stack\" {AT} width=\"{width}cm\" layerHeight=\"{layer}cm\"{taper} items={{{}}} />",
            rng.labels(n)
        );
        let shapes = laid_out(&input, "TaperedStack");
        let layers = units(&shapes, &["trapezoid"]);
        assert_eq!(layers.len(), n, "{input}");
        let inset = |l: &Placed| l.w.min(l.h) * l.adjust["adj"] / 100_000.0;
        for pair in layers.windows(2) {
            let (above, below) = (pair[0], pair[1]);
            near(above.y + above.h, below.y, "layers meet", &input);
            near(
                below.x + inset(below),
                above.x,
                "the left side runs on",
                &input,
            );
            near(
                below.x + below.w - inset(below),
                above.x + above.w,
                "the right side runs on",
                &input,
            );
            // The step is the same up to the adjust value's whole unit, a 100,000th of
            // the short side, twice over at a point, where the preset's pin floors it.
            let unit = above.w.min(above.h).max(below.w.min(below.h)) / 100_000.0;
            assert!(
                (inset(above) - inset(below)).abs() <= 2.0 * unit + SLACK,
                "one step a layer: {} against {}\n{input}",
                inset(above),
                inset(below)
            );
        }
    }
}

/// The centre of `shape`.
fn centre(s: &Placed) -> (f64, f64) {
    (s.x + s.w / 2.0, s.y + s.h / 2.0)
}

#[test]
fn a_cycles_nodes_stand_on_their_circle_and_its_connectors_close_it() {
    let mut rng = Rng(0x5eed_0003);
    for _ in 0..TRIALS {
        let n = rng.int(2, 8);
        let diameter = rng.real(6.0, 14.0);
        let input = format!(
            "<Cycle key=\"loop\" {AT} diameter=\"{diameter}cm\" items={{{}}} />",
            rng.labels(n)
        );
        let shapes = laid_out(&input, "Cycle");
        let nodes = units(&shapes, &["ellipse"]);
        assert_eq!(nodes.len(), n, "{input}");
        let mid = (
            nodes.iter().map(|s| centre(s).0).sum::<f64>() / n as f64,
            nodes.iter().map(|s| centre(s).1).sum::<f64>() / n as f64,
        );
        let radius = diameter / 2.0 * 360_000.0;
        for node in &nodes {
            near(
                apart(centre(node), mid),
                radius,
                "a node on the circle",
                &input,
            );
        }
        assert_eq!(connectors_end_on_their_sites(&shapes, &input), n, "{input}");
    }
}

#[test]
fn a_hub_and_spokes_items_stand_on_their_circle_joined_to_the_centre() {
    let mut rng = Rng(0x5eed_0004);
    for _ in 0..TRIALS {
        let n = rng.int(1, 8);
        let radius = rng.real(3.0, 7.0);
        let input = format!(
            "<HubSpoke key=\"hub\" {AT} radius=\"{radius}cm\" center={:?} items={{{}}} />",
            rng.words(1),
            rng.labels(n)
        );
        let shapes = laid_out(&input, "HubSpoke");
        let nodes = units(&shapes, &["ellipse"]);
        assert_eq!(nodes.len(), n + 1, "{input}");
        let hub = centre(nodes[0]);
        for node in &nodes[1..] {
            near(
                apart(centre(node), hub),
                radius * 360_000.0,
                "an item on the circle",
                &input,
            );
        }
        assert_eq!(connectors_end_on_their_sites(&shapes, &input), n, "{input}");
    }
}

/// A generated tree of up to `depth` levels, as TSX.
fn tree(rng: &mut Rng, depth: usize) -> String {
    let n = rng.int(1, 3);
    let items: Vec<String> = (0..n)
        .map(|_| {
            let label = format!("{:?}", rng.words(1));
            if depth > 1 && rng.int(0, 2) > 0 {
                format!("{{ text: {label}, items: {} }}", tree(rng, depth - 1))
            } else {
                label
            }
        })
        .collect();
    format!("[{}]", items.join(", "))
}

#[test]
fn a_hierarchys_siblings_stand_equally_apart_joined_to_their_parent() {
    let mut rng = Rng(0x5eed_0005);
    for _ in 0..TRIALS {
        let gap = rng.real(0.1, 0.6);
        let input = format!(
            "<Hierarchy key=\"org\" {AT} siblingGap=\"{gap}cm\" nodeWidth=\"3cm\" items={{[{{ text: \"Root\", items: {} }}]}} />",
            tree(&mut rng, 3)
        );
        let shapes = laid_out(&input, "Hierarchy");
        let nodes = units(&shapes, &["roundRect"]);
        let mut rows: BTreeMap<i64, Vec<&Placed>> = BTreeMap::new();
        for n in &nodes {
            rows.entry(n.y as i64).or_default().push(n);
        }
        for row in rows.values() {
            for pair in row.windows(2) {
                near(
                    pair[1].x - (pair[0].x + pair[0].w),
                    gap * 360_000.0,
                    "siblings apart",
                    &input,
                );
            }
        }
        assert_eq!(
            connectors_end_on_their_sites(&shapes, &input),
            nodes.len() - 1,
            "one connector a child: {input}"
        );
    }
}

#[test]
fn lanes_share_their_height_and_hold_their_items() {
    let mut rng = Rng(0x5eed_0006);
    for _ in 0..TRIALS {
        let lanes = rng.int(1, 4);
        let steps = rng.int(1, 4);
        let items: Vec<String> = (0..rng.int(1, 6))
            .map(|_| {
                format!(
                    "{{ lane: {}, step: {}, text: {:?} }}",
                    rng.int(0, lanes - 1),
                    rng.int(0, steps - 1),
                    rng.words(1)
                )
            })
            .collect();
        let input = format!(
            "<Lanes key=\"plan\" {AT} width=\"24cm\" height=\"{}cm\" lanes={{{}}} steps={{{steps}}} items={{[{}]}} />",
            lanes * 3,
            rng.labels(lanes),
            items.join(", ")
        );
        let shapes = laid_out(&input, "Lanes");
        let labels: Vec<&Placed> = shapes
            .iter()
            .filter(|s| s.preset == "rect" && !s.connector)
            .collect();
        assert_eq!(labels.len(), lanes, "{input}");
        for pair in labels.windows(2) {
            near(pair[0].h, pair[1].h, "lanes share the height", &input);
            near(pair[0].y + pair[0].h, pair[1].y, "lanes meet", &input);
        }
        for item in units(&shapes, &["roundRect"]) {
            let lane = labels
                .iter()
                .find(|l| item.y >= l.y - SLACK && item.y + item.h <= l.y + l.h + SLACK);
            assert!(lane.is_some(), "an item inside a lane: {input}");
        }
    }
}

#[test]
fn a_quadrants_cells_are_equal() {
    let mut rng = Rng(0x5eed_0007);
    for _ in 0..TRIALS {
        let axes = match rng.int(0, 3) {
            0 => String::new(),
            1 => " xAxis=\"Effort\"".into(),
            2 => " yAxis=\"Impact\"".into(),
            _ => " xAxis=\"Effort\" yAxis=\"Impact\"".into(),
        };
        let input = format!(
            "<Quadrant key=\"q\" {AT} width=\"{}cm\" height=\"{}cm\"{axes} items={{{}}} />",
            rng.real(8.0, 20.0),
            rng.real(6.0, 12.0),
            rng.labels(4)
        );
        let shapes = laid_out(&input, "Quadrant");
        let cells: Vec<&Placed> = shapes
            .iter()
            .filter(|s| !s.connector && s.preset == "rect")
            .take(4)
            .collect();
        for c in &cells[1..] {
            near(c.w, cells[0].w, "cells equally wide", &input);
            near(c.h, cells[0].h, "cells equally tall", &input);
        }
    }
}

#[test]
fn a_venns_shared_label_sits_at_the_shared_regions_centre() {
    let mut rng = Rng(0x5eed_0008);
    for _ in 0..TRIALS {
        let n = rng.int(2, 3);
        let size = rng.real(4.0, 9.0);
        let overlap = rng.real(0.1, 0.6);
        let input = format!(
            "<Venn key=\"v\" {AT} size=\"{size}cm\" overlap={{{overlap}}} shared=\"Both\" items={{{}}} />",
            rng.labels(n)
        );
        let shapes = laid_out(&input, "Venn");
        let circles = units(&shapes, &["ellipse"]);
        assert_eq!(circles.len(), n, "{input}");
        near(
            apart(centre(circles[0]), centre(circles[1])),
            size * 360_000.0 * (1.0 - overlap),
            "circles apart by their overlap",
            &input,
        );
        let mid = (
            circles.iter().map(|s| centre(s).0).sum::<f64>() / n as f64,
            circles.iter().map(|s| centre(s).1).sum::<f64>() / n as f64,
        );
        let label = shapes.iter().find(|s| s.text == "Both").unwrap();
        near(centre(label).0, mid.0, "the shared label's centre", &input);
        near(centre(label).1, mid.1, "the shared label's centre", &input);
    }
}
