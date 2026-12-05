//! The relationship diagrams: content units and their relations, drawn with `Box`es,
//! preset shapes and keyed connectors (`docs/design/components.md`, relationship diagram
//! components).
//!
//! Every diagram keeps one contract. Its props are the units and their relations, never
//! coordinates. Its expansion reads only its props, so it does not know its final size: a
//! value that depends on a size takes that size as a required prop and the expansion
//! computes from it, and each registration (a seam two shapes share, a connector's end on
//! a shape) is fixed by a value the expansion writes. A connector names the shapes it joins
//! by key and site (`from`, `to`), so it stays attached in PowerPoint, and the layout
//! routes its box between the two sites. The keys of a diagram's shapes are the diagram's
//! key followed by the unit's place (`steps.0`, `org.1.0`), so a diagram with connectors
//! needs a key.

use std::collections::BTreeMap;

use typecore_units::authored::length_emu;

use super::palette::{self, Palette};
use super::{Call, Expanded, js, node, num, obj, text};
use typecore_registry::node::{Child, Node, Prop};

/// The adjust value a chevron and a home plate are drawn with: the point's depth as a
/// share of the shape's short side, in thousandths of a percent.
pub(crate) const CHEVRON_ADJUST: f64 = 50_000.0;

/// sin 60°, for the triangle three Venn circles stand on.
const SIN_60: f64 = 0.866_025_403_784_438_6;

fn length(call: &mut Call<'_>, name: &str, required: bool) -> Result<Option<f64>, String> {
    match call.take(name) {
        None if required => Err(format!("takes {name}, a length")),
        None => Ok(None),
        Some(Prop::String(s)) => match length_emu(&s) {
            Some(v) if v > 0.0 => Ok(Some(v)),
            _ => Err(format!("{name} is a positive length, not {s}")),
        },
        Some(Prop::Number(n)) if n > 0.0 => Ok(Some(n)),
        Some(_) => Err(format!("{name} is a positive length")),
    }
}

/// The items of a diagram: text, at least `min` of them.
fn texts(call: &mut Call<'_>, name: &str, min: usize) -> Result<Vec<String>, String> {
    let Some(Prop::List(list)) = call.take(name) else {
        return Err(format!("takes {name}, a list of text"));
    };
    let out: Vec<String> = list
        .iter()
        .map(|p| match p {
            Prop::String(_) | Prop::Number(_) => Ok(js::string(p)),
            _ => Err(format!("{name} is a list of text")),
        })
        .collect::<Result<_, _>>()?;
    if out.len() < min {
        return Err(format!("takes at least {min} {name}"));
    }
    Ok(out)
}

fn key_of(call: &Call<'_>) -> Result<String, String> {
    call.key
        .map(str::to_string)
        .ok_or_else(|| "needs a key: its connectors name its shapes by it".to_string())
}

fn emu(v: f64) -> Prop {
    num(v.round_ties_even())
}

/// An absolutely placed item's props: its top-left corner and size, in EMU.
fn placed_at(x: f64, y: f64, w: f64, h: f64) -> Vec<(&'static str, Prop)> {
    vec![
        ("position", text("absolute")),
        (
            "inset",
            text(&format!(
                "{}emu auto auto {}emu",
                y.round_ties_even(),
                x.round_ties_even()
            )),
        ),
        ("width", emu(w)),
        ("height", emu(h)),
    ]
}

/// The look of a diagram's shapes: their fill and their text's color and size.
#[derive(Clone)]
struct Look {
    fill: Prop,
    /// The text color the author gave; none leaves each unit's to its fill.
    color: Option<Prop>,
    size: Prop,
    /// The palette of the master the diagram's slide stands on, read only where `color` is
    /// none.
    palette: Option<Palette>,
}

impl Look {
    /// The text color of a unit filled with `fill`: the author's, else the one of `bg1` and
    /// `tx1` that stands further from the fill in the master's theme.
    fn text_on(&self, fill: &Prop) -> Prop {
        match &self.color {
            Some(color) => color.clone(),
            None => palette::text_on(fill, self.palette.as_ref()),
        }
    }

    /// The same look with `color` for every unit.
    fn colored(&self, color: Prop) -> Look {
        Look {
            color: Some(color),
            ..self.clone()
        }
    }
}

fn look(call: &mut Call<'_>) -> Look {
    let color = call.take("color");
    let palette = if color.is_none() {
        call.palette()
    } else {
        None
    };
    Look {
        fill: call
            .take("fill")
            .unwrap_or_else(|| obj([("scheme", text("accent1"))])),
        color,
        size: call.take("textSize").unwrap_or_else(|| text("14pt")),
        palette,
    }
}

/// A preset shape holding `label` centred, with `props` beside its geometry and fill.
fn unit(
    label: &str,
    geometry: Prop,
    fill: Prop,
    look: &Look,
    key: Option<String>,
    props: Vec<(&str, Prop)>,
) -> Node {
    let color = look.text_on(&fill);
    let mut p = BTreeMap::from([
        ("geometry".to_string(), geometry),
        ("fill".to_string(), fill),
        ("line".to_string(), text("none")),
    ]);
    for (k, v) in props {
        p.insert(k.to_string(), v);
    }
    let run = node(
        "R",
        BTreeMap::from([
            ("color".to_string(), color),
            ("size".to_string(), look.size.clone()),
        ]),
        vec![Child::Text(label.to_string())],
    );
    let paragraph = node(
        "P",
        BTreeMap::from([("align".to_string(), text("ctr"))]),
        vec![Child::from(run)],
    );
    // Units are small: their text keeps a narrow inset all round.
    let inset = num(45_720.0);
    p.insert(
        "txBody".to_string(),
        obj([(
            "bodyPr",
            obj([
                ("anchor", text("ctr")),
                ("lIns", inset.clone()),
                ("tIns", inset.clone()),
                ("rIns", inset.clone()),
                ("bIns", inset),
            ]),
        )]),
    );
    Node {
        key,
        ..node("Shape", p, vec![Child::from(paragraph)])
    }
}

/// A connector of `preset` from site `from.1` of the shape keyed `from.0` to site `to.1`
/// of `to.0`, an arrowhead at its end; out of its container's flow, the layout routes it.
fn connector(key: String, preset: &str, from: (&str, usize), to: (&str, usize)) -> Node {
    let end = |(k, site): (&str, usize)| obj([("shape", text(k)), ("site", num(site as f64))]);
    let props = BTreeMap::from([
        ("position".to_string(), text("absolute")),
        ("geometry".to_string(), text(preset)),
        (
            "line".to_string(),
            obj([
                ("width", text("1.25pt")),
                (
                    "color",
                    obj([
                        ("scheme", text("tx1")),
                        ("lumMod", text("50%")),
                        ("lumOff", text("50%")),
                    ]),
                ),
            ]),
        ),
        (
            "spPr".to_string(),
            obj([("ln", obj([("tailEnd", obj([("type", text("triangle"))]))]))]),
        ),
        ("from".to_string(), end(from)),
        ("to".to_string(), end(to)),
    ]);
    Node {
        key: Some(key),
        ..node("Connector", props, Vec::new())
    }
}

/// The site of a `w` by `h` shape of `preset` at `origin` nearest to `toward`.
pub(crate) fn nearest_site(
    preset: &str,
    origin: (f64, f64),
    w: f64,
    h: f64,
    toward: (f64, f64),
) -> usize {
    let Some(def) = typecore_model::geometry::preset(preset) else {
        return 0;
    };
    let mut best = (0, f64::INFINITY);
    for (i, s) in def
        .connection_sites(w, h, &BTreeMap::new())
        .iter()
        .enumerate()
    {
        let (dx, dy) = (origin.0 + s.x - toward.0, origin.1 + s.y - toward.1);
        let d = dx * dx + dy * dy;
        if d < best.1 - 1e-6 {
            best = (i, d);
        }
    }
    best.0
}

/// The point at `angle` (radians, from the top, clockwise) on a circle of `radius` about
/// `centre`.
pub(crate) fn on_circle(centre: (f64, f64), radius: f64, angle: f64) -> (f64, f64) {
    (
        centre.0 + radius * libm::sin(angle),
        centre.1 - radius * libm::cos(angle),
    )
}

/// The angle of item `i` of `n` round a circle, the first at the top.
pub(crate) fn item_angle(i: usize, n: usize) -> f64 {
    2.0 * std::f64::consts::PI * i as f64 / n as f64
}

/// A box of `w` by `h` holding `children`, which place themselves in it.
fn canvas(w: f64, h: f64, children: Vec<Node>) -> Node {
    node(
        "Box",
        BTreeMap::from([
            ("width".to_string(), emu(w)),
            ("height".to_string(), emu(h)),
        ]),
        children.into_iter().map(Child::from).collect(),
    )
}

/// Steps in order: a row whose first step is a home plate and the rest chevrons, each
/// step's point set into the next one's notch.
pub(super) fn chevron_steps(mut call: Call<'_>) -> Expanded {
    let steps = texts(&mut call, "items", 1)?;
    let height = length(&mut call, "stepHeight", true)?.unwrap_or_default();
    let look = look(&mut call);
    // The point's depth: the short side is the height, as no step is narrower than it.
    let depth = height * CHEVRON_ADJUST / 100_000.0;
    let children = steps
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let preset = if i == 0 { "homePlate" } else { "chevron" };
            let mut props = vec![
                ("height", emu(height)),
                ("minWidth", emu(height)),
                ("flexGrow", num(1.0)),
                ("flexBasis", num(0.0)),
            ];
            if i > 0 {
                props.push((
                    "margin",
                    text(&format!("0emu 0emu 0emu {}emu", -depth.round_ties_even())),
                ));
            }
            let geometry = obj([
                ("preset", text(preset)),
                ("adjust", obj([("adj", num(CHEVRON_ADJUST))])),
            ]);
            Child::from(unit(
                label,
                geometry,
                look.fill.clone(),
                &look,
                call.key.map(|k| format!("{k}.{i}")),
                props,
            ))
        })
        .collect();
    Ok(node(
        "Box",
        BTreeMap::from([("flexDirection".to_string(), text("row"))]),
        children,
    ))
}

/// A closed sequence: nodes round a circle of `diameter`, each joined to the next by a
/// curved connector and the last to the first.
pub(super) fn cycle(mut call: Call<'_>) -> Expanded {
    let key = key_of(&call)?;
    let items = texts(&mut call, "items", 2)?;
    let diameter = length(&mut call, "diameter", true)?.unwrap_or_default();
    let n = items.len();
    let chord = 2.0 * (diameter / 2.0) * libm::sin(std::f64::consts::PI / n as f64);
    let node_size =
        length(&mut call, "nodeSize", false)?.unwrap_or_else(|| (chord * 0.6).min(diameter * 0.4));
    let look = look(&mut call);
    let side = diameter + node_size;
    let centre = (side / 2.0, side / 2.0);
    let centres: Vec<(f64, f64)> = (0..n)
        .map(|i| on_circle(centre, diameter / 2.0, item_angle(i, n)))
        .collect();
    let mut children: Vec<Node> = items
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let (cx, cy) = centres[i];
            unit(
                label,
                text("ellipse"),
                look.fill.clone(),
                &look,
                Some(format!("{key}.{i}")),
                placed_at(
                    cx - node_size / 2.0,
                    cy - node_size / 2.0,
                    node_size,
                    node_size,
                ),
            )
        })
        .collect();
    for i in 0..n {
        let j = (i + 1) % n;
        let corner = |c: (f64, f64)| (c.0 - node_size / 2.0, c.1 - node_size / 2.0);
        let from = nearest_site(
            "ellipse",
            corner(centres[i]),
            node_size,
            node_size,
            centres[j],
        );
        let to = nearest_site(
            "ellipse",
            corner(centres[j]),
            node_size,
            node_size,
            centres[i],
        );
        children.push(connector(
            format!("{key}.link{i}"),
            "curvedConnector3",
            (&format!("{key}.{i}"), from),
            (&format!("{key}.{j}"), to),
        ));
    }
    Ok(canvas(side, side, children))
}

/// One unit of a hierarchy and its place: the path of indices from the root.
struct Level {
    rows: Vec<Vec<(Vec<usize>, String)>>,
}

fn tree_items(list: &[Prop], path: &[usize], depth: usize, out: &mut Level) -> Result<(), String> {
    for (i, item) in list.iter().enumerate() {
        let mut here = path.to_vec();
        here.push(i);
        let (label, sub) = match item {
            Prop::String(_) | Prop::Number(_) => (js::string(item), None),
            Prop::Object(o) => match o.get("text") {
                Some(t @ (Prop::String(_) | Prop::Number(_))) => (js::string(t), o.get("items")),
                _ => return Err("an item is text or { text, items }".into()),
            },
            _ => return Err("an item is text or { text, items }".into()),
        };
        if out.rows.len() <= depth {
            out.rows.push(Vec::new());
        }
        out.rows[depth].push((here.clone(), label));
        match sub {
            None | Some(Prop::Null) => {}
            Some(Prop::List(children)) => tree_items(children, &here, depth + 1, out)?,
            Some(_) => return Err("an item's items is a list".into()),
        }
    }
    Ok(())
}

fn path_key(key: &str, path: &[usize]) -> String {
    let parts: Vec<String> = path.iter().map(ToString::to_string).collect();
    format!("{key}.{}", parts.join("."))
}

/// Above and below: one row per level, siblings `siblingGap` apart, each child joined to
/// its parent by a bent connector from the parent's bottom to the child's top.
pub(super) fn hierarchy(mut call: Call<'_>) -> Expanded {
    let key = key_of(&call)?;
    let Some(Prop::List(roots)) = call.take("items") else {
        return Err("takes items, a tree of text".into());
    };
    if roots.is_empty() {
        return Err("takes at least 1 items".into());
    }
    let mut levels = Level { rows: Vec::new() };
    tree_items(&roots, &[], 0, &mut levels)?;
    let width = length(&mut call, "nodeWidth", false)?.unwrap_or(1_645_920.0);
    let level_gap = length(&mut call, "levelGap", false)?.unwrap_or(457_200.0);
    let sibling_gap = length(&mut call, "siblingGap", false)?.unwrap_or(228_600.0);
    let look = look(&mut call);
    let mut children: Vec<Child> = levels
        .rows
        .iter()
        .map(|row| {
            let nodes = row
                .iter()
                .map(|(path, label)| {
                    Child::from(unit(
                        label,
                        text("roundRect"),
                        look.fill.clone(),
                        &look,
                        Some(path_key(&key, path)),
                        vec![("width", emu(width))],
                    ))
                })
                .collect();
            Child::from(node(
                "Box",
                BTreeMap::from([
                    ("flexDirection".to_string(), text("row")),
                    ("justifyContent".to_string(), text("center")),
                    ("alignItems".to_string(), text("start")),
                    ("gap".to_string(), emu(sibling_gap)),
                ]),
                nodes,
            ))
        })
        .collect();
    // The bottom and top sites of a rounded rectangle, as the standard lists them.
    const BOTTOM: usize = 2;
    const TOP: usize = 0;
    for row in levels.rows.iter().skip(1) {
        for (path, _) in row {
            let parent = &path[..path.len() - 1];
            children.push(Child::from(connector(
                format!("{}.link", path_key(&key, path)),
                "bentConnector3",
                (&path_key(&key, parent), BOTTOM),
                (&path_key(&key, path), TOP),
            )));
        }
    }
    Ok(node(
        "Box",
        BTreeMap::from([
            ("flexDirection".to_string(), text("column")),
            ("alignItems".to_string(), text("center")),
            ("gap".to_string(), emu(level_gap)),
        ]),
        children,
    ))
}

/// Membership and order: a grid of one row per lane, its first column the lane's name, an
/// item in the cell of its lane and step. The rows share the height equally.
pub(super) fn lanes(mut call: Call<'_>) -> Expanded {
    let lanes = texts(&mut call, "lanes", 1)?;
    let steps = match call.get("steps") {
        Some(Prop::Number(n)) if *n >= 1.0 && n.fract() == 0.0 => {
            let n = *n as usize;
            call.take("steps");
            vec![None; n]
        }
        Some(Prop::List(_)) => texts(&mut call, "steps", 1)?
            .into_iter()
            .map(Some)
            .collect(),
        _ => return Err("takes steps: how many, or their names".into()),
    };
    let Some(Prop::List(items)) = call.take("items") else {
        return Err("takes items, each { lane, step, text }".into());
    };
    let label_width = length(&mut call, "laneLabelWidth", false)?.unwrap_or(1_371_600.0);
    let look = look(&mut call);
    let header = steps.iter().any(Option::is_some);
    let first_row = usize::from(header) + 1;
    let mut children = Vec::new();
    if header {
        for (c, name) in steps.iter().enumerate() {
            children.push(Child::from(unit(
                name.as_deref().unwrap_or_default(),
                text("rect"),
                obj([("scheme", text("bg2"))]),
                &look.colored(obj([("scheme", text("tx1"))])),
                None,
                vec![
                    ("gridRow", text("1")),
                    ("gridColumn", text(&(c + 2).to_string())),
                ],
            )));
        }
    }
    for (r, lane) in lanes.iter().enumerate() {
        let row = (r + first_row).to_string();
        children.push(Child::from(unit(
            lane,
            text("rect"),
            obj([("scheme", text("bg2")), ("lumMod", text("90%"))]),
            &look.colored(obj([("scheme", text("tx1"))])),
            None,
            vec![
                ("gridRow", text(&row)),
                ("gridColumn", text("1")),
                ("minHeight", num(0.0)),
            ],
        )));
    }
    for item in &items {
        let Prop::Object(o) = item else {
            return Err("an item is { lane, step, text }".into());
        };
        let lane = match o.get("lane") {
            Some(Prop::Number(n))
                if n.fract() == 0.0 && *n >= 0.0 && (*n as usize) < lanes.len() =>
            {
                *n as usize
            }
            Some(Prop::String(s)) => lanes
                .iter()
                .position(|l| l == s)
                .ok_or_else(|| format!("no lane is named {s}"))?,
            _ => return Err("an item's lane is a lane's name or its index from 0".into()),
        };
        let step = match o.get("step") {
            Some(Prop::Number(n))
                if n.fract() == 0.0 && *n >= 0.0 && (*n as usize) < steps.len() =>
            {
                *n as usize
            }
            _ => {
                return Err(format!(
                    "an item's step is an index from 0 below {}",
                    steps.len()
                ));
            }
        };
        let label = match o.get("text") {
            Some(t @ (Prop::String(_) | Prop::Number(_))) => js::string(t),
            _ => return Err("an item has text".into()),
        };
        children.push(Child::from(unit(
            &label,
            text("roundRect"),
            look.fill.clone(),
            &look,
            None,
            vec![
                ("gridRow", text(&(lane + first_row).to_string())),
                ("gridColumn", text(&(step + 2).to_string())),
                ("margin", text("0.05in")),
                ("minWidth", num(0.0)),
                ("minHeight", num(0.0)),
            ],
        )));
    }
    let columns = std::iter::once(format!("{}emu", label_width.round_ties_even()))
        .chain(steps.iter().map(|_| "1fr".to_string()))
        .collect::<Vec<_>>()
        .join(" ");
    let mut rows: Vec<String> = Vec::new();
    if header {
        rows.push("auto".into());
    }
    rows.extend(lanes.iter().map(|_| "1fr".to_string()));
    Ok(node(
        "Box",
        BTreeMap::from([
            ("display".to_string(), text("grid")),
            ("gridTemplateColumns".to_string(), text(&columns)),
            ("gridTemplateRows".to_string(), text(&rows.join(" "))),
        ]),
        children,
    ))
}

/// The centres of Venn circles of `diameter` overlapping by `overlap` of it, in a box
/// whose top-left is the origin; and the box's size.
pub(crate) fn venn_centres(
    count: usize,
    diameter: f64,
    overlap: f64,
) -> (Vec<(f64, f64)>, f64, f64) {
    let r = diameter / 2.0;
    let apart = diameter * (1.0 - overlap);
    if count == 2 {
        (vec![(r, r), (r + apart, r)], diameter + apart, diameter)
    } else {
        let rise = apart * SIN_60;
        (
            vec![(r + apart / 2.0, r), (r, r + rise), (r + apart, r + rise)],
            diameter + apart,
            diameter + rise,
        )
    }
}

/// Overlap: two or three circles of `size` overlapping by `overlap` of it, the label of
/// the shared region at its centre.
pub(super) fn venn(mut call: Call<'_>) -> Expanded {
    let items = texts(&mut call, "items", 2)?;
    if items.len() > 3 {
        return Err("takes two or three items".into());
    }
    let size = length(&mut call, "size", true)?.unwrap_or_default();
    let overlap = match call.take("overlap") {
        None => 0.3,
        Some(Prop::Number(o)) if (0.0..1.0).contains(&o) => o,
        Some(_) => return Err("overlap is a ratio of the size from 0 to below 1".into()),
    };
    let shared = call.take("shared").map(|s| js::string(&s));
    let look = look(&mut call);
    let (centres, w, h) = venn_centres(items.len(), size, overlap);
    let accents = ["accent1", "accent2", "accent3"];
    let mut children: Vec<Node> = items
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let (cx, cy) = centres[i];
            let fill = obj([("scheme", text(accents[i])), ("alpha", text("60%"))]);
            unit(
                label,
                text("ellipse"),
                fill,
                &look,
                None,
                placed_at(cx - size / 2.0, cy - size / 2.0, size, size),
            )
        })
        .collect();
    if let Some(label) = shared {
        let n = centres.len() as f64;
        let cx = centres.iter().map(|c| c.0).sum::<f64>() / n;
        let cy = centres.iter().map(|c| c.1).sum::<f64>() / n;
        // The label's box is centred on the shared region; its text may run past the
        // region's narrow waist.
        let (w, h) = (size * 0.5, size * 0.25);
        // The label has no fill of its own: it stands on the circles it is shared by.
        let label_look = look.colored(
            look.color
                .clone()
                .unwrap_or_else(|| obj([("scheme", text("tx1"))])),
        );
        children.push(unit(
            &label,
            text("rect"),
            text("none"),
            &label_look,
            None,
            placed_at(cx - w / 2.0, cy - h / 2.0, w, h),
        ));
    }
    Ok(canvas(w, h, children))
}

/// Two axes in contrast: a two-by-two grid of equal cells, with the axes' labels.
pub(super) fn quadrant(mut call: Call<'_>) -> Expanded {
    let items = texts(&mut call, "items", 4)?;
    if items.len() != 4 {
        return Err("takes four items: top left, top right, bottom left, bottom right".into());
    }
    let x_axis = call.take("xAxis").map(|s| js::string(&s));
    let y_axis = call.take("yAxis").map(|s| js::string(&s));
    let look = look(&mut call);
    let column0 = usize::from(y_axis.is_some());
    let mut children = Vec::new();
    let accents = ["accent1", "accent2", "accent3", "accent4"];
    for (i, label) in items.iter().enumerate() {
        children.push(Child::from(unit(
            label,
            text("rect"),
            obj([("scheme", text(accents[i]))]),
            &look,
            None,
            vec![
                ("gridRow", text(&(i / 2 + 1).to_string())),
                ("gridColumn", text(&(i % 2 + 1 + column0).to_string())),
                // A cell's text does not widen its track: the tracks share the grid.
                ("minWidth", num(0.0)),
                ("minHeight", num(0.0)),
            ],
        )));
    }
    let axis_look = look.colored(obj([("scheme", text("tx1"))]));
    if let Some(label) = &y_axis {
        let mut shape = unit(
            label,
            text("rect"),
            text("none"),
            &axis_look,
            None,
            vec![("gridRow", text("1 / 3")), ("gridColumn", text("1"))],
        );
        // The y axis's label runs up the side.
        shape.props.insert(
            "txBody".to_string(),
            obj([(
                "bodyPr",
                obj([("anchor", text("ctr")), ("vert", text("vert270"))]),
            )]),
        );
        children.push(Child::from(shape));
    }
    if let Some(label) = &x_axis {
        children.push(Child::from(unit(
            label,
            text("rect"),
            text("none"),
            &axis_look,
            None,
            vec![
                ("gridRow", text("3")),
                (
                    "gridColumn",
                    text(&format!("{} / {}", column0 + 1, column0 + 3)),
                ),
            ],
        )));
    }
    let mut columns = Vec::new();
    if y_axis.is_some() {
        columns.push("auto");
    }
    columns.extend(["1fr", "1fr"]);
    let mut rows = vec!["1fr", "1fr"];
    if x_axis.is_some() {
        rows.push("auto");
    }
    Ok(node(
        "Box",
        BTreeMap::from([
            ("display".to_string(), text("grid")),
            ("gridTemplateColumns".to_string(), text(&columns.join(" "))),
            ("gridTemplateRows".to_string(), text(&rows.join(" "))),
            ("gap".to_string(), text("0.05in")),
        ]),
        children,
    ))
}

/// Each layer's bottom width and whole adjust value, top first, for a stack whose base is
/// `width` wide, whose layers are `height` tall and whose sides step in by `taper` a layer.
/// The stack is built from the base up: a layer's top edge, its bottom less twice the inset
/// its whole adjust value draws, is the bottom of the layer above, so the layers meet
/// exactly however the adjust values round.
pub(crate) fn tapered_layers(n: usize, width: f64, taper: f64, height: f64) -> Vec<(f64, f64)> {
    let height = height.round_ties_even();
    let mut bottom = width.round_ties_even();
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let short = bottom.min(height).max(1.0);
        // The preset pins its adjust value at half the width over the short side.
        let most = (50_000.0 * bottom / short).floor();
        let adjust = (taper * 100_000.0 / short).round_ties_even().min(most);
        out.push((bottom, adjust));
        bottom = (bottom - 2.0 * short * adjust / 100_000.0)
            .round_ties_even()
            .max(0.0);
    }
    out.reverse();
    out
}

/// A ranking: trapezoids stacked top to bottom, each one wider than the one above by the
/// same step, so the stack's sides run as straight lines.
pub(super) fn tapered_stack(mut call: Call<'_>) -> Expanded {
    let items = texts(&mut call, "items", 1)?;
    let width = length(&mut call, "width", true)?.unwrap_or_default();
    let height = length(&mut call, "layerHeight", true)?.unwrap_or_default();
    let n = items.len();
    // By default the top layer keeps a top edge as wide as each step it narrows by.
    let taper = length(&mut call, "taper", false)?.unwrap_or(width / (2.0 * (n + 1) as f64));
    if 2.0 * taper * n as f64 > width + 0.5 {
        return Err(
            "taper narrows the top layer past nothing: give a smaller taper or a wider width"
                .into(),
        );
    }
    let look = look(&mut call);
    let layers = tapered_layers(n, width, taper, height);
    let children = items
        .iter()
        .zip(layers)
        .map(|(label, (bottom, adjust))| {
            let geometry = obj([
                ("preset", text("trapezoid")),
                ("adjust", obj([("adj", num(adjust))])),
            ]);
            Child::from(unit(
                label,
                geometry,
                look.fill.clone(),
                &look,
                None,
                vec![("width", emu(bottom)), ("height", emu(height))],
            ))
        })
        .collect();
    Ok(node(
        "Box",
        BTreeMap::from([
            ("flexDirection".to_string(), text("column")),
            ("alignItems".to_string(), text("center")),
        ]),
        children,
    ))
}

/// A centre and what it connects to: the items round a circle of `radius`, each joined to
/// the centre by a straight connector.
pub(super) fn hub_spoke(mut call: Call<'_>) -> Expanded {
    let key = key_of(&call)?;
    let hub = match call.take("center") {
        Some(c @ (Prop::String(_) | Prop::Number(_))) => js::string(&c),
        _ => return Err("takes center, text".into()),
    };
    let items = texts(&mut call, "items", 1)?;
    let radius = length(&mut call, "radius", true)?.unwrap_or_default();
    let n = items.len();
    let node_size = length(&mut call, "nodeSize", false)?.unwrap_or(radius * 0.5);
    let hub_size = length(&mut call, "centerSize", false)?.unwrap_or(node_size * 1.2);
    let look = look(&mut call);
    let side = 2.0 * radius + node_size.max(hub_size);
    let centre = (side / 2.0, side / 2.0);
    let hub_key = format!("{key}.center");
    let hub_corner = (centre.0 - hub_size / 2.0, centre.1 - hub_size / 2.0);
    let mut children = vec![unit(
        &hub,
        text("ellipse"),
        obj([("scheme", text("accent2"))]),
        &look,
        Some(hub_key.clone()),
        placed_at(hub_corner.0, hub_corner.1, hub_size, hub_size),
    )];
    for (i, label) in items.iter().enumerate() {
        let c = on_circle(centre, radius, item_angle(i, n));
        let corner = (c.0 - node_size / 2.0, c.1 - node_size / 2.0);
        children.push(unit(
            label,
            text("ellipse"),
            look.fill.clone(),
            &look,
            Some(format!("{key}.{i}")),
            placed_at(corner.0, corner.1, node_size, node_size),
        ));
        let from = nearest_site("ellipse", hub_corner, hub_size, hub_size, c);
        let to = nearest_site("ellipse", corner, node_size, node_size, centre);
        children.push(connector(
            format!("{key}.link{i}"),
            "straightConnector1",
            (&hub_key, from),
            (&format!("{key}.{i}"), to),
        ));
    }
    Ok(canvas(side, side, children))
}
