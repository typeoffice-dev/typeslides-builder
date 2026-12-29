//! The value of its own an effect takes beside what every effect takes: the side it comes from,
//! how far it turns, the size it grows to, how clear it becomes, the colour it changes to or the
//! path it moves along.

use std::collections::BTreeMap;

use super::super::{js, num, obj, text};
use super::nodes::{at, children, list, number, thousandths};
use super::presets::FROM;
use super::props::{given, percent, percent_of, stated_percent};
use crate::convenience::color;
use crate::restructure::{Colors, fold_color};
use typecore_registry::node::{Node, Prop};
use typeslides_model::motion::{self, MotionPath};

/// What an effect component takes of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Takes {
    Nothing,
    Side,
    Turn,
    Size,
    Amount,
    Color,
    Path,
}

impl Takes {
    /// The prop it is stated in.
    pub fn prop(self) -> Option<&'static str> {
        match self {
            Takes::Nothing => None,
            Takes::Side => Some("from"),
            Takes::Turn => Some("by"),
            Takes::Size => Some("size"),
            Takes::Amount => Some("amount"),
            Takes::Color => Some("color"),
            Takes::Path => Some("path"),
        }
    }
}

/// That value.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Own {
    Nothing,
    Side(&'static str),
    /// How far it turns, in 60,000ths of a degree, negative to turn back.
    Turn(f64),
    Size(Size),
    /// How clear the target becomes, in thousandths of a percent.
    Amount(f64),
    /// A colour as a call states it.
    Color(Prop),
    Path(Path),
}

/// The size an effect grows its target to, in thousandths of a percent of its own.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Size {
    /// The width and the height at the end of the pass.
    To([f64; 2]),
    /// The size at each moment of the pass: the moment's share of it, and the size.
    Keys(Vec<[f64; 2]>),
}

/// The path an effect moves its target along.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Path {
    /// The path in the file's own commands, in shares of the slide's width and height.
    pub commands: String,
    /// PowerPoint's number of the kind of path, 0 for one drawn by hand.
    pub preset: f64,
    /// `None` for a path no more is kept of than that it has points.
    pub marks: Option<Marks>,
}

/// What PowerPoint keeps of a path for editing it.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Marks {
    /// A letter for the kind of each point.
    points: Option<String>,
    /// How far the path was turned, in 60,000ths of a degree.
    angle: Option<f64>,
    /// The middle of the path, in thousandths of a percent of the slide's width and height.
    center: Option<[f64; 2]>,
}

/// The path of an effect that states none, PowerPoint's own line down, and its number.
const LINE_DOWN: (&str, f64) = (motion::LINE_DOWN, 42.0);

/// A degree, in the unit angles are written in.
const DEGREE: f64 = 60_000.0;

/// How far an effect turns when it does not say.
const FULL_TURN: f64 = 360.0 * DEGREE;

/// The size an effect grows to when it states none.
const LARGER: Size = Size::To([150_000.0; 2]);

/// How clear a target becomes when the effect does not say.
const HALF: f64 = 50_000.0;

const WHOLE: f64 = 100_000.0;

/// The colour an effect changes to when it states none.
fn accent() -> Prop {
    obj([("scheme", text("accent2"))])
}

impl Own {
    /// What the call `n` states of what its component `takes`.
    pub fn of(takes: Takes, n: &Node) -> Result<Self, String> {
        Ok(match takes {
            Takes::Nothing => Own::Nothing,
            Takes::Side => Own::Side(side(given(n, "from"))?),
            Takes::Turn => Own::Turn(match given(n, "by") {
                None => FULL_TURN,
                Some(stated) => angle(stated).ok_or_else(|| {
                    format!(
                        "by is an angle such as \"90deg\", not {}",
                        js::string(stated)
                    )
                })?,
            }),
            Takes::Size => Own::Size(match given(n, "size") {
                None => LARGER,
                Some(size) => Size::of(size)?,
            }),
            Takes::Amount => {
                let amount = percent(n, "amount")?.unwrap_or(HALF);
                if !(0.0..=WHOLE).contains(&amount) {
                    return Err("amount is between 0% and 100%".into());
                }
                Own::Amount(amount)
            }
            Takes::Color => {
                let stated = given(n, "color").cloned().unwrap_or_else(accent);
                color(&stated).map_err(|problem| problem.message().to_owned())?;
                Own::Color(stated)
            }
            Takes::Path => Own::Path(Path::of(n)?),
        })
    }

    /// What an effect's time node states of what the component `takes`; the caller proves that
    /// writing it again gives the node.
    pub fn read(takes: Takes, ctn: &Prop) -> Option<Self> {
        let nodes = children(at(ctn, &["childTnLst"])?)?;
        let first = |kind: &str| {
            nodes
                .iter()
                .find(|(k, _)| *k == kind)
                .map(|(_, node)| *node)
        };
        Some(match takes {
            Takes::Nothing => Own::Nothing,
            Takes::Side => {
                let subtype = number(at(ctn, &["presetSubtype"])).unwrap_or(0.0);
                Own::Side(FROM.iter().find(|(_, s)| *s == subtype)?.0)
            }
            Takes::Turn => Own::Turn(turn(at(first("animRot")?, &["by"])?)?),
            Takes::Size => Own::Size(match first("animScale") {
                Some(scale) => {
                    let by = |axis: &str| at(scale, &["by", axis]).and_then(thousandths);
                    Size::To([by("x")?, by("y")?])
                }
                None => Size::Keys(size_keys(first("anim")?)?),
            }),
            Takes::Amount => {
                let shown = match at(first("animEffect")?, &["prLst"])? {
                    Prop::String(list) => list.strip_prefix("opacity: ")?.parse::<f64>().ok()?,
                    _ => return None,
                };
                Own::Amount(js::round((1.0 - shown) * WHOLE))
            }
            Takes::Color => Own::Color(fold_color(
                at(first("animClr")?, &["to"])?,
                Colors { scheme: true },
            )?),
            Takes::Path => {
                let motion = first("animMotion")?;
                let Prop::String(commands) = at(motion, &["path"])? else {
                    return None;
                };
                Own::Path(Path {
                    commands: commands.clone(),
                    preset: number(at(ctn, &["presetId"]))?,
                    marks: Marks::read(motion)?,
                })
            }
        })
    }

    /// Puts it into an effect call's props, leaving out what the call takes unwritten.
    pub fn put(&self, props: &mut BTreeMap<String, Prop>) {
        let mut put = |name: &str, value: Prop| {
            props.insert(name.to_string(), value);
        };
        match self {
            Own::Nothing => {}
            Own::Side(side) if *side == "bottom" => {}
            Own::Side(side) => put("from", text(side)),
            Own::Turn(turn) if *turn == FULL_TURN => {}
            Own::Turn(turn) => put("by", stated_angle(*turn)),
            Own::Size(size) if *size == LARGER => {}
            Own::Size(size) => put("size", size.stated()),
            Own::Amount(amount) if *amount == HALF => {}
            Own::Amount(amount) => put("amount", stated_percent(*amount)),
            Own::Color(color) if *color == accent() => {}
            Own::Color(color) => put("color", color.clone()),
            Own::Path(path) => {
                let line_down = (path.commands.as_str(), path.preset) == LINE_DOWN;
                if !line_down {
                    put("path", text(&path.commands));
                    if path.preset != 0.0 {
                        put("preset", num(path.preset));
                    }
                }
                if let Some(marks) = &path.marks {
                    put("marks", marks.stated());
                }
            }
        }
    }
}

/// The side `stated` names, the bottom where it is not written.
fn side(stated: Option<&Prop>) -> Result<&'static str, String> {
    let Some(stated) = stated else {
        return Ok("bottom");
    };
    FROM.iter()
        .map(|(name, _)| *name)
        .find(|name| matches!(stated, Prop::String(s) if s == name))
        .ok_or_else(|| {
            format!(
                "from is top, right, bottom or left, not {}",
                js::string(stated)
            )
        })
}

/// The angle `stated` with its unit, in 60,000ths of a degree; `None` for anything else.
fn angle(stated: &Prop) -> Option<f64> {
    let Prop::String(stated) = stated else {
        return None;
    };
    let degrees = stated.strip_suffix("deg")?.trim().parse::<f64>().ok()?;
    degrees.is_finite().then(|| js::round(degrees * DEGREE))
}

/// The angle a time node states, in 60,000ths of a degree: a number is in that unit, a text
/// carries its own.
pub(super) fn turn(value: &Prop) -> Option<f64> {
    match value {
        Prop::Number(n) => Some(*n),
        stated => angle(stated),
    }
}

fn stated_angle(turn: f64) -> Prop {
    text(&format!("{}deg", js::number(turn / DEGREE)))
}

impl Size {
    fn of(stated: &Prop) -> Result<Self, String> {
        let size_of = |value: &Prop, name: &str| {
            let size = percent_of(value, name)?;
            match size >= 0.0 {
                true => Ok(size),
                false => Err(format!("{name} is at least 0%")),
            }
        };
        match stated {
            Prop::Object(o) => {
                let side = |name: &str| match o.get(name) {
                    None | Some(Prop::Null) => Ok(WHOLE),
                    Some(value) => size_of(value, name),
                };
                Ok(Size::To([side("width")?, side("height")?]))
            }
            Prop::List(items) => {
                let mut keys: Vec<[f64; 2]> = Vec::with_capacity(items.len());
                for item in items {
                    let (Some(moment), Some(size)) = (at(item, &["at"]), at(item, &["size"]))
                    else {
                        return Err("a key of size is { at, size }".into());
                    };
                    let key = [percent_of(moment, "at")?, size_of(size, "size")?];
                    if !(0.0..=WHOLE).contains(&key[0]) {
                        return Err("at is between 0% and 100% of the effect".into());
                    }
                    if keys.last().is_some_and(|last| last[0] >= key[0]) {
                        return Err("the keys of size stand in the order of their at".into());
                    }
                    keys.push(key);
                }
                match keys.len() {
                    0 | 1 => Err("size takes at least two keys".into()),
                    _ => Ok(Size::Keys(keys)),
                }
            }
            one => size_of(one, "size").map(|size| Size::To([size; 2])),
        }
    }

    fn stated(&self) -> Prop {
        match self {
            Size::To([width, height]) if width == height => stated_percent(*width),
            Size::To([width, height]) => Prop::Object(
                [("width", *width), ("height", *height)]
                    .into_iter()
                    .filter(|(_, size)| *size != WHOLE)
                    .map(|(name, size)| (name.to_string(), stated_percent(size)))
                    .collect(),
            ),
            Size::Keys(keys) => Prop::List(
                keys.iter()
                    .map(|[moment, size]| {
                        obj([
                            ("at", stated_percent(*moment)),
                            ("size", stated_percent(*size)),
                        ])
                    })
                    .collect(),
            ),
        }
    }
}

/// `attr`'s own value taken `size` times, in thousandths of a percent, as a formula.
pub(super) fn times(attr: &str, size: f64) -> String {
    match size {
        WHOLE => format!("#{attr}"),
        _ => format!("#{attr}*{}", js::number(size / WHOLE)),
    }
}

/// The sizes an `anim` of the width goes through, where each is its own times a number.
fn size_keys(anim: &Prop) -> Option<Vec<[f64; 2]>> {
    list(at(anim, &["tavLst", "tav"])?)
        .into_iter()
        .map(|key| {
            let Prop::String(formula) = at(key, &["val", "strVal", "val"])? else {
                return None;
            };
            let size = match formula.strip_prefix("#ppt_w")? {
                "" => WHOLE,
                rest => js::round(rest.strip_prefix('*')?.parse::<f64>().ok()? * WHOLE),
            };
            Some([thousandths(at(key, &["tm"])?)?, size])
        })
        .collect()
}

impl Path {
    fn of(n: &Node) -> Result<Self, String> {
        let preset = match given(n, "preset") {
            None => None,
            Some(Prop::Number(id)) if *id >= 0.0 && id.fract() == 0.0 => Some(*id),
            Some(other) => {
                return Err(format!(
                    "preset is PowerPoint's number of a kind of path, not {}",
                    js::string(other)
                ));
            }
        };
        let (commands, own) = match given(n, "path") {
            None => (LINE_DOWN.0.to_string(), LINE_DOWN.1),
            Some(Prop::String(path)) => {
                MotionPath::parse(path).map_err(|why| format!("path {path:?}: {why}"))?;
                (path.clone(), 0.0)
            }
            Some(other) => {
                return Err(format!(
                    "path is a text of commands such as \"M 0 0 L 0.25 0 E\", not {}",
                    js::string(other)
                ));
            }
        };
        Ok(Path {
            commands,
            preset: preset.unwrap_or(own),
            marks: given(n, "marks").map(Marks::of).transpose()?,
        })
    }

    /// The behaviour's own fields for its marks.
    pub fn mark_fields(&self) -> Vec<(&'static str, Prop)> {
        match &self.marks {
            Some(marks) => marks.fields(),
            None => vec![("ptsTypes", text(""))],
        }
    }
}

impl Marks {
    fn of(stated: &Prop) -> Result<Self, String> {
        let form = || "marks is { points, angle, center }".to_owned();
        let Prop::Object(marks) = stated else {
            return Err(form());
        };
        let mut out = Marks {
            points: None,
            angle: None,
            center: None,
        };
        for (name, value) in marks {
            match (name.as_str(), value) {
                (_, Prop::Null) => {}
                ("points", Prop::String(points)) => out.points = Some(points.clone()),
                ("angle", stated) => out.angle = Some(angle(stated).ok_or_else(form)?),
                ("center", Prop::Object(center)) => {
                    let of = |axis: &str| match center.get(axis) {
                        Some(value) => percent_of(value, axis),
                        None => Err("the center of marks is { x, y }".to_owned()),
                    };
                    out.center = Some([of("x")?, of("y")?]);
                }
                _ => return Err(form()),
            }
        }
        Ok(out)
    }

    /// What the behaviour `motion` states of them: no marks where that is an empty list of kinds
    /// alone, which a path without marks writes; `None` for a form no call states.
    fn read(motion: &Prop) -> Option<Option<Self>> {
        let marks = Marks {
            points: match at(motion, &["ptsTypes"]) {
                Some(Prop::String(points)) => Some(points.clone()),
                Some(_) => return None,
                None => None,
            },
            angle: match at(motion, &["rAng"]) {
                Some(stated) => Some(turn(stated)?),
                None => None,
            },
            center: match at(motion, &["rCtr"]) {
                Some(center) => {
                    let of = |axis: &str| at(center, &[axis]).and_then(thousandths);
                    Some([of("x")?, of("y")?])
                }
                None => None,
            },
        };
        let plain =
            marks.points.as_deref() == Some("") && marks.angle.is_none() && marks.center.is_none();
        Some((!plain).then_some(marks))
    }

    fn stated(&self) -> Prop {
        let mut out = BTreeMap::new();
        if let Some(points) = &self.points {
            out.insert("points".to_string(), text(points));
        }
        if let Some(angle) = self.angle {
            out.insert("angle".to_string(), stated_angle(angle));
        }
        if let Some([x, y]) = self.center {
            let center = obj([("x", stated_percent(x)), ("y", stated_percent(y))]);
            out.insert("center".to_string(), center);
        }
        Prop::Object(out)
    }

    fn fields(&self) -> Vec<(&'static str, Prop)> {
        let center = |[x, y]: [f64; 2]| obj([("x", num(x)), ("y", num(y))]);
        [
            ("ptsTypes", self.points.as_deref().map(text)),
            ("rAng", self.angle.map(num)),
            ("rCtr", self.center.map(center)),
        ]
        .into_iter()
        .filter_map(|(field, value)| Some((field, value?)))
        .collect()
    }
}
