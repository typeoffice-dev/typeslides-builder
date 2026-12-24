//! The effects, picture fill mode, connection, custom geometry and header/footer
//! conveniences.

use typecore_model::geometry::site_guide;
use typecore_units::authored::length_emu;

use super::*;

/// `effects`: `"none"`, an empty effect list that stops the style's effects, or the
/// effect list's own props.
pub(super) fn effects(value: &Prop) -> Result<Prop, Problem> {
    match value {
        Prop::String(v) if v == "none" => Ok(Prop::Bool(true)),
        Prop::Object(_) => Ok(value.clone()),
        _ => Err(bad(
            "effects is \"none\" or an effect list { outerShdw, glow, … }",
        )),
    }
}

/// An element's own props given as a convenience: an object, or `true` for the element
/// with nothing in it.
pub(super) fn element_props(value: &Prop, what: &str) -> Result<Prop, Problem> {
    match value {
        Prop::Object(_) | Prop::Bool(true) => Ok(value.clone()),
        _ => Err(bad(format!("{what} is an object of its element's props"))),
    }
}

/// `fillMode`: how a picture fills its frame, as the element of `a:blipFill` that says so:
/// `"stretch"` (the frame, `a:stretch/a:fillRect`), `"tile"`, or `{ tile: { offsetX,
/// offsetY, scaleX, scaleY, flip, align } }`.
pub(super) fn fill_mode(value: &Prop) -> Result<(&'static str, Prop), Problem> {
    match value {
        Prop::String(v) if v == "stretch" => {
            Ok(("stretch", obj(vec![("fillRect", Prop::Bool(true))])))
        }
        Prop::String(v) if v == "tile" => Ok(("tile", Prop::Bool(true))),
        Prop::Object(o) if o.len() == 1 && o.contains_key("tile") => {
            let Some(Prop::Object(tile)) = o.get("tile") else {
                return Err(bad(
                    "fillMode.tile is { offsetX, offsetY, scaleX, scaleY, flip, align }",
                ));
            };
            let mut out = Props::new();
            for (k, v) in tile {
                let to = match k.as_str() {
                    "offsetX" => "tx",
                    "offsetY" => "ty",
                    "scaleX" => "sx",
                    "scaleY" => "sy",
                    "flip" => "flip",
                    "align" => "algn",
                    other => return Err(bad(format!("fillMode.tile has no {other}"))),
                };
                out.insert(to.into(), v.clone());
            }
            Ok(("tile", Prop::Object(out)))
        }
        Prop::String(other) => Err(Problem::new(
            Code::EnumInvalid,
            format!("fillMode {other:?} is neither \"stretch\" nor \"tile\""),
        )
        .actual(other.as_str())
        .expected(["stretch", "tile"])),
        _ => Err(bad("fillMode is \"stretch\", \"tile\" or { tile: { … } }")),
    }
}

/// `from` and `to` of a connector: `{ shape, site }`, the key of a shape of the same part
/// and the index of its connection site, as `a:stCxn` or `a:endCxn`, whose key resolves to
/// the shape's id when the part is written. None for `{ x, y }`, a point the end stands at,
/// which the element does not hold ([`free_end`]).
pub(super) fn connection(value: &Prop) -> Result<Option<Prop>, Problem> {
    let Prop::Object(o) = value else {
        return Err(bad("a connector's end is { shape, site } or { x, y }"));
    };
    if is_point(o) {
        return point(o).map(|_| None);
    }
    if let Some(other) = o.keys().find(|k| *k != "shape" && *k != "site") {
        return Err(bad(format!("a connection has no {other}")));
    }
    let shape = match o.get("shape") {
        Some(v @ (Prop::String(_) | Prop::Number(_))) => v.clone(),
        _ => return Err(bad("a connection names its shape by key")),
    };
    let site = match o.get("site") {
        Some(Prop::Number(n)) if *n >= 0.0 && n.fract() == 0.0 => Prop::Number(*n),
        _ => return Err(bad("a connection's site is the index of a connection site")),
    };
    Ok(Some(obj(vec![("id", shape), ("idx", site)])))
}

/// The point the end `value` of a connector stands at, in EMU, where it is given as one.
pub(crate) fn free_end(value: &Prop) -> Option<(i64, i64)> {
    match value {
        Prop::Object(o) if is_point(o) => point(o).ok(),
        _ => None,
    }
}

/// Whether the end `o` of a connector is a point rather than a shape's connection site.
fn is_point(o: &Props) -> bool {
    o.contains_key("x") || o.contains_key("y")
}

fn point(o: &Props) -> Result<(i64, i64), Problem> {
    if let Some(other) = o.keys().find(|k| *k != "x" && *k != "y") {
        return Err(bad(format!("a point a connector ends at has no {other}")));
    }
    let at = |name: &str| {
        let emu = match o.get(name) {
            Some(Prop::Number(n)) => Some(*n),
            Some(Prop::String(s)) => length_emu(s),
            _ => None,
        };
        emu.map(|v| v.round_ties_even() as i64)
            .ok_or_else(|| bad(format!("a point a connector ends at has {name}, a length")))
    };
    Ok((at("x")?, at("y")?))
}

/// Whether a `geometry` value is a custom geometry rather than a preset.
pub(super) fn is_custom_geometry(value: &Prop) -> bool {
    matches!(value, Prop::Object(o) if o.contains_key("custom") || o.contains_key("paths"))
}

/// A custom `geometry`: `{ custom }`, the custom geometry's own props, or `{ paths }`,
/// each path `{ width, height, d, fill?, stroke? }` with its commands written as
/// `M x y`, `L x y`, `Q x1 y1 x y`, `C x1 y1 x2 y2 x y` and `Z` in the path's own
/// coordinates. A path geometry is written as PowerPoint 16.114 writes a freeform: no adjust
/// values or handles, a connection site at every point a command ends on with the guides that
/// place it ([`site_guide`]), and the text rectangle the whole shape.
pub(super) fn custom_geometry(value: &Prop) -> Result<Prop, Problem> {
    let Prop::Object(g) = value else {
        return Err(bad("a custom geometry is { custom } or { paths }"));
    };
    if g.len() != 1 {
        return Err(bad(
            "a custom geometry is { custom } or { paths }, not both",
        ));
    }
    if let Some(custom) = g.get("custom") {
        return element_props(custom, "geometry.custom");
    }
    let Some(Prop::List(paths)) = g.get("paths") else {
        return Err(bad("geometry.paths is a list of { width, height, d }"));
    };
    if paths.is_empty() {
        return Err(bad("geometry.paths holds at least one path"));
    }
    let paths = paths.iter().map(path).collect::<Result<Vec<_>, _>>()?;
    let (guides, sites) = connection_sites(&paths);
    let paths = paths.into_iter().map(|p| p.props).collect();
    Ok(obj(vec![
        ("avLst", Prop::Bool(true)),
        ("gdLst", obj(vec![("gd", Prop::List(guides))])),
        ("ahLst", Prop::Bool(true)),
        ("cxnLst", obj(vec![("cxn", Prop::List(sites))])),
        (
            "rect",
            obj(vec![
                ("l", s("l")),
                ("t", s("t")),
                ("r", s("r")),
                ("b", s("b")),
            ]),
        ),
        ("pathLst", obj(vec![("path", Prop::List(paths))])),
    ]))
}

/// One path of a `{ paths }` geometry: its element's props, its size and the points its commands
/// end on, in order.
struct DrawnPath {
    props: Prop,
    size: (i64, i64),
    ends: Vec<(i64, i64)>,
}

/// The guides and the connection sites of `paths`: a site at every point a command ends on,
/// leaving at angle 0, and the two guides that place it.
fn connection_sites(paths: &[DrawnPath]) -> (Vec<Prop>, Vec<Prop>) {
    let (mut guides, mut sites) = (Vec::new(), Vec::new());
    let ends = paths
        .iter()
        .flat_map(|p| p.ends.iter().map(|end| (*end, p.size)));
    for (i, (end, size)) in ends.enumerate() {
        let [x, y] = site_guide(i, end, size);
        sites.push(obj(vec![
            ("ang", s("0")),
            ("pos", obj(vec![("x", s(&x.0)), ("y", s(&y.0))])),
        ]));
        guides.extend([x, y].map(|(name, fmla)| obj(vec![("name", s(&name)), ("fmla", s(&fmla))])));
    }
    (guides, sites)
}

/// Reads one path of a `{ paths }` geometry.
fn path(value: &Prop) -> Result<DrawnPath, Problem> {
    let Prop::Object(p) = value else {
        return Err(bad("a path is { width, height, d }"));
    };
    let mut out = Props::new();
    let mut size = (0, 0);
    let mut ends = Vec::new();
    for (k, v) in p {
        match k.as_str() {
            "width" | "height" => {
                let Prop::Number(n) = v else {
                    return Err(bad(format!("a path's {k} is a number of path units")));
                };
                if *n <= 0.0 || n.fract() != 0.0 {
                    return Err(bad(format!("a path's {k} is a whole number above 0")));
                }
                let whole = *n as i64;
                if k == "width" {
                    size.0 = whole;
                    out.insert("w".into(), v.clone());
                } else {
                    size.1 = whole;
                    out.insert("h".into(), v.clone());
                }
            }
            "fill" | "stroke" => {
                out.insert(k.clone(), v.clone());
            }
            "d" => {
                let Prop::String(d) = v else {
                    return Err(bad("a path's d is its commands"));
                };
                let commands = path_commands(d)?;
                ends = commands.ends;
                out.insert("choice".into(), Prop::List(commands.elements));
            }
            other => return Err(bad(format!("a path has no {other}"))),
        }
    }
    for k in ["w", "h", "choice"] {
        if !out.contains_key(k) {
            let name = match k {
                "w" => "width",
                "h" => "height",
                _ => "d",
            };
            return Err(bad(format!("a path has a {name}")));
        }
    }
    Ok(DrawnPath {
        props: Prop::Object(out),
        size,
        ends,
    })
}

/// The commands a path's `d` takes.
const PATH_COMMANDS: [&str; 5] = ["M", "L", "Q", "C", "Z"];

/// The commands of a path's `d`: the mixed list of its command elements, and the point each ends on,
/// in order; closing a figure ends on none.
struct PathCommands {
    elements: Vec<Prop>,
    ends: Vec<(i64, i64)>,
}

/// The path commands of `d`.
fn path_commands(d: &str) -> Result<PathCommands, Problem> {
    let tokens: Vec<&str> = d
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .collect();
    let mut out = Vec::new();
    let mut ends = Vec::new();
    let mut i = 0;
    let point = |i: &mut usize| -> Result<(i64, i64), Problem> {
        let mut xy = [0; 2];
        for v in &mut xy {
            let t = tokens
                .get(*i)
                .ok_or_else(|| bad("a path command lacks a coordinate"))?;
            let n: f64 = t
                .parse()
                .map_err(|_| bad(format!("{t:?} is not a path coordinate")))?;
            if n.fract() != 0.0 {
                return Err(bad(format!("{t} is not a whole path coordinate")));
            }
            *v = n as i64;
            *i += 1;
        }
        Ok((xy[0], xy[1]))
    };
    while i < tokens.len() {
        let command = tokens[i];
        i += 1;
        let (variant, points) = match command {
            "M" => ("moveTo", 1),
            "L" => ("lnTo", 1),
            "Q" => ("quadBezTo", 2),
            "C" => ("cubicBezTo", 3),
            "Z" | "z" => {
                out.push(obj(vec![("close", Prop::Bool(true))]));
                continue;
            }
            other => {
                return Err(Problem::new(
                    Code::EnumInvalid,
                    format!("{other:?} is no path command; a path takes M, L, Q, C and Z"),
                )
                .actual(other)
                .expected(PATH_COMMANDS));
            }
        };
        let pts = (0..points)
            .map(|_| point(&mut i))
            .collect::<Result<Vec<_>, _>>()?;
        ends.extend(pts.last());
        let coordinates = |p: &(i64, i64)| {
            obj(vec![
                ("x", Prop::Number(p.0 as f64)),
                ("y", Prop::Number(p.1 as f64)),
            ])
        };
        let pt = match &pts[..] {
            [only] => coordinates(only),
            several => Prop::List(several.iter().map(coordinates).collect()),
        };
        out.push(obj(vec![(variant, obj(vec![("pt", pt)]))]));
    }
    match out.first() {
        Some(Prop::Object(o)) if o.contains_key("moveTo") => Ok(PathCommands {
            elements: out,
            ends,
        }),
        _ => Err(bad("a path starts with M")),
    }
}

/// `headerFooter`: which of the slide number, header, footer and date placeholders the
/// master's slides show, as `p:hf`. A flag left out keeps the schema's default, shown.
pub(super) fn header_footer(value: &Prop) -> Result<Prop, Problem> {
    let Prop::Object(o) = value else {
        return Err(bad(
            "headerFooter is { slideNumber, header, footer, dateTime }",
        ));
    };
    let mut out = Props::new();
    for (k, v) in o {
        let to = match k.as_str() {
            "slideNumber" => "sldNum",
            "header" => "hdr",
            "footer" => "ftr",
            "dateTime" => "dt",
            other => return Err(bad(format!("headerFooter has no {other}"))),
        };
        if !matches!(v, Prop::Bool(_)) {
            return Err(bad(format!("headerFooter.{k} is true or false")));
        }
        out.insert(to.into(), v.clone());
    }
    Ok(if out.is_empty() {
        Prop::Bool(true)
    } else {
        Prop::Object(out)
    })
}
