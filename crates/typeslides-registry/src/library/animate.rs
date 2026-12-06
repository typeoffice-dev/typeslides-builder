//! `Animate`: a slide's effects in the order they play, each one of PowerPoint's presets
//! written with the time nodes PowerPoint writes for it (`testing/powerpoint-probes/effects`).
//! An effect starts on a click, with the previous effect or after it; a first effect that
//! starts with or after the previous one starts with the slide. The registry adds
//! the build list and each effect's build group, which depend on the kind of shape the
//! effect targets. A `Kept` child holds an imported effect no preset writes: its time node
//! as read, numbered and started where it stands like the presets.

use std::collections::BTreeMap;

use super::{Call, Expanded, js, node, num, obj, text};
use typecore_registry::node::{Child, Node, Prop};

/// `from` and PowerPoint's preset subtype for it.
const FROM: &[(&str, f64)] = &[("top", 1.0), ("right", 2.0), ("bottom", 4.0), ("left", 8.0)];
/// `from` and the direction of the wipe filter, as PowerPoint writes it.
const WIPE: &[(&str, &str)] = &[
    ("top", "up"),
    ("right", "right"),
    ("bottom", "down"),
    ("left", "left"),
];
const STARTS: &[&str] = &["onClick", "withPrevious", "afterPrevious"];

/// One behaviour of a preset, in the order it is written.
#[derive(Clone, Copy)]
enum Behaviour {
    Show,
    Hide,
    /// `animEffect` with its transition and filter; `None` takes the wipe filter of `from`.
    Filter(&'static str, Option<&'static str>),
    /// `anim` of an attribute from a value to a value, additive or not.
    Move(&'static str, Value, Value, bool),
    /// `anim` growing an attribute from zero.
    Grow(&'static str),
}

/// A value a `Move` takes, fixed or chosen by `from`.
#[derive(Clone, Copy)]
enum Value {
    Fixed(&'static str),
    /// The fly-in start: the edge `from` names on this axis, else the shape's own place.
    FlyX,
    FlyY,
}

/// Each preset: its name, ID, class, subtype (fixed, or `None` for the one of `from`),
/// default duration in milliseconds and behaviours.
struct Preset {
    name: &'static str,
    id: f64,
    class: &'static str,
    subtype: Option<f64>,
    duration: f64,
    behaviours: &'static [Behaviour],
}

const PRESETS: &[Preset] = &[
    Preset {
        name: "Appear",
        id: 1.0,
        class: "entr",
        subtype: Some(0.0),
        duration: 0.0,
        behaviours: &[Behaviour::Show],
    },
    Preset {
        name: "Fade",
        id: 10.0,
        class: "entr",
        subtype: Some(0.0),
        duration: 500.0,
        behaviours: &[Behaviour::Show, Behaviour::Filter("in", Some("fade"))],
    },
    Preset {
        name: "FlyIn",
        id: 2.0,
        class: "entr",
        subtype: None,
        duration: 500.0,
        behaviours: &[
            Behaviour::Show,
            Behaviour::Move("ppt_x", Value::FlyX, Value::Fixed("#ppt_x"), true),
            Behaviour::Move("ppt_y", Value::FlyY, Value::Fixed("#ppt_y"), true),
        ],
    },
    Preset {
        name: "Wipe",
        id: 22.0,
        class: "entr",
        subtype: None,
        duration: 500.0,
        behaviours: &[Behaviour::Show, Behaviour::Filter("in", None)],
    },
    Preset {
        name: "Zoom",
        id: 23.0,
        class: "entr",
        subtype: Some(16.0),
        duration: 500.0,
        behaviours: &[
            Behaviour::Show,
            Behaviour::Grow("ppt_w"),
            Behaviour::Grow("ppt_h"),
        ],
    },
    Preset {
        name: "Split",
        id: 16.0,
        class: "entr",
        subtype: Some(21.0),
        duration: 500.0,
        behaviours: &[
            Behaviour::Show,
            Behaviour::Filter("in", Some("barn(inVertical)")),
        ],
    },
    Preset {
        name: "FloatIn",
        id: 42.0,
        class: "entr",
        subtype: Some(0.0),
        duration: 1000.0,
        behaviours: &[
            Behaviour::Show,
            Behaviour::Filter("in", Some("fade")),
            Behaviour::Move(
                "ppt_x",
                Value::Fixed("#ppt_x"),
                Value::Fixed("#ppt_x"),
                false,
            ),
            Behaviour::Move(
                "ppt_y",
                Value::Fixed("#ppt_y+.1"),
                Value::Fixed("#ppt_y"),
                false,
            ),
        ],
    },
    Preset {
        name: "FadeOut",
        id: 10.0,
        class: "exit",
        subtype: Some(0.0),
        duration: 500.0,
        behaviours: &[Behaviour::Filter("out", Some("fade")), Behaviour::Hide],
    },
];

/// One effect component `Animate` takes, as a gallery lists it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectPreset {
    /// The component's name.
    pub name: &'static str,
    /// PowerPoint's `presetClass`: `entr` or `exit`.
    pub class: &'static str,
    /// Whether the effect takes a `from` side.
    pub directional: bool,
    /// The duration in seconds it plays for when its `duration` is not written, the one
    /// PowerPoint writes for the preset.
    pub duration: f64,
}

/// The effect components `Animate` takes, in the order the gallery lists them.
pub fn effect_presets() -> impl Iterator<Item = EffectPreset> {
    PRESETS.iter().map(|p| EffectPreset {
        name: p.name,
        class: p.class,
        directional: p.subtype.is_none(),
        duration: p.duration / 1000.0,
    })
}

/// Whether `name` is one of the effects `Animate` plays.
pub(super) fn is_effect(name: &str) -> bool {
    name == KEPT || PRESETS.iter().any(|p| p.name == name)
}

/// The child of `Animate` that holds an imported effect no preset writes.
pub(crate) const KEPT: &str = "Kept";

/// An effect as `Animate` reads it.
struct Effect<'n> {
    preset: &'static Preset,
    target: String,
    start: String,
    duration: Option<f64>,
    delay: f64,
    from: &'n str,
}

/// An effect's `start`, `onClick` when it writes none.
fn start_of(n: &Node) -> Result<String, String> {
    let start = match n.props.get("start").filter(|p| **p != Prop::Null) {
        None => "onClick".to_string(),
        Some(s) => js::string(s),
    };
    if !STARTS.contains(&start.as_str()) {
        return Err(format!(
            "start is onClick, withPrevious or afterPrevious, not {start}"
        ));
    }
    Ok(start)
}

fn effect(n: &Node) -> Result<Effect<'_>, String> {
    let preset = PRESETS
        .iter()
        .find(|p| p.name == n.component)
        .ok_or_else(|| "Animate holds effects only".to_string())?;
    let get = |k: &str| n.props.get(k).filter(|p| **p != Prop::Null);
    let target = match get("target") {
        Some(Prop::String(s)) => s.clone(),
        _ => return Err("an effect names its target shape by key".into()),
    };
    let start = start_of(n)?;
    let from = match get("from") {
        None => "bottom",
        Some(Prop::String(s)) if FROM.iter().any(|(k, _)| k == s) => s.as_str(),
        Some(other) => {
            return Err(format!(
                "from is top, right, bottom or left, not {}",
                js::string(other)
            ));
        }
    };
    let seconds = |k: &str| -> Result<Option<f64>, String> {
        match get(k) {
            None => Ok(None),
            Some(Prop::Number(s)) => Ok(Some(*s)),
            Some(_) => Err(format!("an effect's {k} is a number of seconds")),
        }
    };
    Ok(Effect {
        preset,
        target,
        start,
        duration: seconds("duration")?,
        delay: seconds("delay")?.unwrap_or(0.0),
        from,
    })
}

/// A `Kept` effect as `Animate` reads it: its time node as imported, without its number,
/// start or build group, and the delay and duration in milliseconds that time node writes.
struct Kept {
    start: String,
    ctn: BTreeMap<String, Prop>,
    delay: f64,
    duration: f64,
}

fn kept(n: &Node) -> Result<Kept, String> {
    let start = start_of(n)?;
    let ctn = match n.props.get("effect").and_then(|e| at(e, &["cTn"])) {
        Some(Prop::Object(o)) => o.clone(),
        _ => return Err("Kept holds its effect's time node as effect: { cTn }".into()),
    };
    let ctn_prop = Prop::Object(ctn.clone());
    let delay = number(at(&ctn_prop, &["stCondLst", "cond", "delay"])).unwrap_or(0.0);
    let duration = at(&ctn_prop, &["childTnLst"])
        .and_then(behaviours)
        .and_then(|b| played(&b))
        .unwrap_or(0.0);
    Ok(Kept {
        start,
        ctn,
        delay,
        duration,
    })
}

/// One child of `Animate`.
enum Entry<'n> {
    Preset(Effect<'n>),
    Kept(Kept),
}

impl Entry<'_> {
    fn start(&self) -> &str {
        match self {
            Entry::Preset(e) => &e.start,
            Entry::Kept(k) => &k.start,
        }
    }
}

/// Numbers every time node under `value` (each `cTn` object), outer first, in document order.
fn number_nodes(value: &mut Prop, ids: &mut Ids) {
    match value {
        Prop::Object(o) => {
            for (k, v) in o.iter_mut() {
                if k == "cTn" {
                    number_ctn(v, ids);
                } else {
                    number_nodes(v, ids);
                }
            }
        }
        Prop::List(items) => {
            for v in items {
                number_nodes(v, ids);
            }
        }
        _ => {}
    }
}

fn number_ctn(value: &mut Prop, ids: &mut Ids) {
    match value {
        Prop::Object(o) => {
            o.insert("id".to_string(), ids.next());
            for (k, v) in o.iter_mut() {
                if k != "id" {
                    number_nodes(v, ids);
                }
            }
        }
        Prop::List(items) => {
            for v in items {
                number_ctn(v, ids);
            }
        }
        _ => {}
    }
}

/// Time node ids, numbered in document order as PowerPoint numbers them.
struct Ids(f64);

impl Ids {
    fn next(&mut self) -> Prop {
        self.0 += 1.0;
        num(self.0)
    }
}

fn delay_cond(delay: Prop) -> Prop {
    obj([("cond", obj([("delay", delay)]))])
}

/// A behaviour that sets the target's visibility at `delay`.
fn visibility(id: Prop, target: &Prop, value: &str, delay: f64) -> Prop {
    obj([(
        "set",
        obj([
            (
                "cBhvr",
                obj([
                    (
                        "cTn",
                        obj([
                            ("id", id),
                            ("dur", num(1.0)),
                            ("fill", text("hold")),
                            ("stCondLst", delay_cond(num(delay))),
                        ]),
                    ),
                    ("tgtEl", target.clone()),
                    (
                        "attrNameLst",
                        obj([("attrName", Prop::List(vec![text("style.visibility")]))]),
                    ),
                ]),
            ),
            ("to", obj([("strVal", obj([("val", text(value))]))])),
        ]),
    )])
}

fn str_val(v: &str) -> Prop {
    obj([("strVal", obj([("val", text(v))]))])
}

fn anim(
    id: Prop,
    duration: f64,
    target: &Prop,
    attr: &str,
    additive: bool,
    from: Prop,
    to: Prop,
) -> Prop {
    let mut c_bhvr = BTreeMap::new();
    if additive {
        c_bhvr.insert("additive".to_string(), text("base"));
    }
    c_bhvr.insert(
        "cTn".to_string(),
        obj([("id", id), ("dur", num(duration)), ("fill", text("hold"))]),
    );
    c_bhvr.insert("tgtEl".to_string(), target.clone());
    c_bhvr.insert(
        "attrNameLst".to_string(),
        obj([("attrName", Prop::List(vec![text(attr)]))]),
    );
    obj([(
        "anim",
        obj([
            ("calcmode", text("lin")),
            ("valueType", text("num")),
            ("cBhvr", Prop::Object(c_bhvr)),
            (
                "tavLst",
                obj([(
                    "tav",
                    Prop::List(vec![
                        obj([("tm", num(0.0)), ("val", from)]),
                        obj([("tm", num(100_000.0)), ("val", to)]),
                    ]),
                )]),
            ),
        ]),
    )])
}

fn lookup<T: Copy>(table: &[(&str, T)], key: &str) -> Option<T> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

impl Value {
    fn resolve(self, from: &str) -> String {
        match self {
            Value::Fixed(v) => v.to_string(),
            Value::FlyX => match from {
                "left" => "0-#ppt_w/2".into(),
                "right" => "1+#ppt_w/2".into(),
                _ => "#ppt_x".into(),
            },
            Value::FlyY => match from {
                "top" => "0-#ppt_h/2".into(),
                "bottom" => "1+#ppt_h/2".into(),
                _ => "#ppt_y".into(),
            },
        }
    }
}

/// One step of the main sequence: a click's par and its groups.
struct Group {
    at: f64,
    end: f64,
    nodes: Vec<Prop>,
    id: Prop,
}

struct Click {
    id: Prop,
    /// Whether the step starts with the slide, as an effect that starts with or after the
    /// previous one does when it stands first.
    auto: bool,
    groups: Vec<Group>,
}

/// A slide's effects, played in order, as the slide's timing.
pub(super) fn animate(call: Call<'_>) -> Expanded {
    let mut effects = Vec::new();
    for child in call.children {
        match child {
            Child::Node(n) if n.component == KEPT => effects.push(Entry::Kept(kept(n)?)),
            Child::Node(n) => effects.push(Entry::Preset(effect(n)?)),
            Child::Text(t) if t.trim().is_empty() => {}
            Child::Text(_) => return Err("Animate holds effects only".into()),
        }
    }
    if effects.is_empty() {
        return Err("Animate holds at least one effect".into());
    }
    let mut ids = Ids(0.0);
    let root_id = ids.next();
    let main_id = ids.next();
    let mut clicks: Vec<Click> = Vec::new();
    for entry in &effects {
        let start = entry.start();
        if start == "onClick" || clicks.is_empty() {
            clicks.push(Click {
                id: ids.next(),
                auto: start != "onClick",
                groups: Vec::new(),
            });
        }
        let Some(click) = clicks.last_mut() else {
            return Err("Animate holds at least one effect".into());
        };
        if start != "withPrevious" || click.groups.is_empty() {
            let at = click.groups.last().map_or(0.0, |g| g.end);
            click.groups.push(Group {
                at,
                end: at,
                nodes: Vec::new(),
                id: ids.next(),
            });
        }
        let Some(group) = click.groups.last_mut() else {
            return Err("Animate holds at least one effect".into());
        };
        let node_type = match start {
            "onClick" => "clickEffect",
            "withPrevious" => "withEffect",
            _ => "afterEffect",
        };
        let e = match entry {
            Entry::Preset(e) => e,
            Entry::Kept(k) => {
                // The kept time node as imported, numbered and started where it stands.
                let mut ctn = k.ctn.clone();
                ctn.insert("nodeType".to_string(), text(node_type));
                let mut ctn = Prop::Object(ctn);
                number_ctn(&mut ctn, &mut ids);
                group.nodes.push(obj([("cTn", ctn)]));
                group.end = group.end.max(group.at + k.delay + k.duration.max(1.0));
                continue;
            }
        };
        let preset = e.preset;
        let duration = match e.duration {
            None => preset.duration,
            Some(d) => js::round(d * 1000.0),
        };
        let delay = js::round(e.delay * 1000.0);
        let node_id = ids.next();
        let subtype = preset
            .subtype
            .or_else(|| lookup(FROM, e.from))
            .unwrap_or(0.0);
        let target = obj([("spTgt", obj([("spid", text(&e.target))]))]);
        let mut behaviours = Vec::new();
        for b in preset.behaviours {
            behaviours.push(match *b {
                Behaviour::Show => visibility(ids.next(), &target, "visible", 0.0),
                Behaviour::Hide => {
                    visibility(ids.next(), &target, "hidden", (duration - 1.0).max(0.0))
                }
                Behaviour::Filter(transition, filter) => {
                    let filter = match filter {
                        Some(f) => f.to_string(),
                        None => format!("wipe({})", lookup(WIPE, e.from).unwrap_or("down")),
                    };
                    obj([(
                        "animEffect",
                        obj([
                            ("transition", text(transition)),
                            ("filter", text(&filter)),
                            (
                                "cBhvr",
                                obj([
                                    ("cTn", obj([("id", ids.next()), ("dur", num(duration))])),
                                    ("tgtEl", target.clone()),
                                ]),
                            ),
                        ]),
                    )])
                }
                Behaviour::Move(attr, start, end, additive) => anim(
                    ids.next(),
                    duration,
                    &target,
                    attr,
                    additive,
                    str_val(&start.resolve(e.from)),
                    str_val(&end.resolve(e.from)),
                ),
                Behaviour::Grow(attr) => anim(
                    ids.next(),
                    duration,
                    &target,
                    attr,
                    false,
                    obj([("fltVal", obj([("val", num(0.0))]))]),
                    str_val(&format!("#{attr}")),
                ),
            });
        }
        group.nodes.push(obj([(
            "cTn",
            obj([
                ("id", node_id),
                ("presetId", num(preset.id)),
                ("presetClass", text(preset.class)),
                ("presetSubtype", num(subtype)),
                ("fill", text("hold")),
                ("nodeType", text(node_type)),
                ("stCondLst", delay_cond(num(delay))),
                ("childTnLst", obj([("choice", Prop::List(behaviours))])),
            ]),
        )]));
        group.end = group.end.max(group.at + delay + duration.max(1.0));
    }
    let hold = |id: Prop, conds: Prop, par: Vec<Prop>| {
        obj([(
            "cTn",
            obj([
                ("id", id),
                ("fill", text("hold")),
                ("stCondLst", conds),
                ("childTnLst", obj([("par", Prop::List(par))])),
            ]),
        )])
    };
    // A step that starts with the slide waits for a click like the others and also begins
    // with the main sequence (PowerPoint's own form of an effect that starts first with or
    // after the previous one).
    let auto_cond = obj([(
        "cond",
        Prop::List(vec![
            obj([("delay", text("indefinite"))]),
            obj([
                ("evt", text("onBegin")),
                ("delay", num(0.0)),
                ("tn", obj([("val", main_id.clone())])),
            ]),
        ]),
    )]);
    let click_pars: Vec<Prop> = clicks
        .into_iter()
        .map(|c| {
            let groups = c
                .groups
                .into_iter()
                .map(|g| hold(g.id, delay_cond(num(g.at)), g.nodes))
                .collect();
            let conds = match c.auto {
                true => auto_cond.clone(),
                false => delay_cond(text("indefinite")),
            };
            hold(c.id, conds, groups)
        })
        .collect();
    let slide_target = obj([("sldTgt", Prop::Bool(true))]);
    let main = obj([
        ("id", main_id),
        ("dur", text("indefinite")),
        ("nodeType", text("mainSeq")),
        ("childTnLst", obj([("par", Prop::List(click_pars))])),
    ]);
    let cond = |evt: &str| {
        obj([(
            "cond",
            obj([
                ("evt", text(evt)),
                ("delay", num(0.0)),
                ("tgtEl", slide_target.clone()),
            ]),
        )])
    };
    let root = obj([
        ("id", root_id),
        ("dur", text("indefinite")),
        ("restart", text("never")),
        ("nodeType", text("tmRoot")),
        (
            "childTnLst",
            obj([(
                "seq",
                obj([
                    ("concurrent", Prop::Bool(true)),
                    ("nextAc", text("seek")),
                    ("cTn", main),
                    ("prevCondLst", cond("onPrev")),
                    ("nextCondLst", cond("onNext")),
                ]),
            )]),
        ),
    ]);
    let props = BTreeMap::from([("tnLst".to_string(), obj([("par", obj([("cTn", root)]))]))]);
    Ok(node("SlideTiming", props, Vec::new()))
}

/// The effects that write `timing` (a slide's `p:timing` as props), read back from its main
/// sequence: R9 (`docs/design/import-restructuring.md`). `None` when it has a form `Animate`
/// does not write; a reading is only a candidate, which the expansion proves.
pub(crate) fn effects_of(timing: &Prop) -> Option<Vec<Node>> {
    let root = at(timing, &["tnLst", "par", "cTn"])?;
    let main = at(root, &["childTnLst", "seq", "cTn"])?;
    let mut out = Vec::new();
    for click in list(at(main, &["childTnLst", "par"])?) {
        for group in list(at(click, &["cTn", "childTnLst", "par"])?) {
            for effect in list(at(group, &["cTn", "childTnLst", "par"])?) {
                let ctn = at(effect, &["cTn"])?;
                out.push(read_effect(ctn).or_else(|| keep_effect(ctn))?);
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The value at `path`, stepping into a list that holds one element as the element: the
/// import writes a field that may repeat as a list even when it holds one.
fn at<'p>(value: &'p Prop, path: &[&str]) -> Option<&'p Prop> {
    path.iter().try_fold(value, |v, k| match one(v) {
        Prop::Object(o) => o.get(*k),
        _ => None,
    })
}

fn one(value: &Prop) -> &Prop {
    match value {
        Prop::List(items) if items.len() == 1 => &items[0],
        other => other,
    }
}

/// A field that holds one element or a list of them.
fn list(value: &Prop) -> Vec<&Prop> {
    match value {
        Prop::List(items) => items.iter().collect(),
        one => vec![one],
    }
}

fn number(value: Option<&Prop>) -> Option<f64> {
    match value? {
        Prop::Number(n) => Some(*n),
        Prop::String(s) => s.parse().ok(),
        _ => None,
    }
}

/// One effect's time node as the effect component that writes it.
fn read_effect(ctn: &Prop) -> Option<Node> {
    let id = number(at(ctn, &["presetId"]))?;
    let Prop::String(class) = at(ctn, &["presetClass"])? else {
        return None;
    };
    let subtype = number(at(ctn, &["presetSubtype"])).unwrap_or(0.0);
    let preset = PRESETS
        .iter()
        .find(|p| p.id == id && p.class == class && p.subtype.is_none_or(|s| s == subtype))?;
    let mut props = BTreeMap::new();
    let behaviours = behaviours(at(ctn, &["childTnLst"])?)?;
    let target = behaviours.iter().find_map(first_target)?;
    props.insert("target".to_string(), text(&target));
    if preset.subtype.is_none() {
        let (from, _) = FROM.iter().find(|(_, s)| *s == subtype)?;
        if *from != "bottom" {
            props.insert("from".to_string(), text(from));
        }
    }
    let start = match at(ctn, &["nodeType"])? {
        Prop::String(s) if s == "clickEffect" => "onClick",
        Prop::String(s) if s == "withEffect" => "withPrevious",
        Prop::String(s) if s == "afterEffect" => "afterPrevious",
        _ => return None,
    };
    if start != "onClick" {
        props.insert("start".to_string(), text(start));
    }
    let delay = number(at(ctn, &["stCondLst", "cond", "delay"])).unwrap_or(0.0);
    if delay != 0.0 {
        props.insert("delay".to_string(), num(delay / 1000.0));
    }
    let duration = played(&behaviours);
    if let Some(d) = duration
        && d != preset.duration
    {
        props.insert("duration".to_string(), num(d / 1000.0));
    }
    Some(node(preset.name, props, Vec::new()))
}

/// How long an effect plays, in milliseconds: its animating behaviours' own duration; a
/// visibility set lasts 1 ms.
fn played(behaviours: &[Prop]) -> Option<f64> {
    behaviours
        .iter()
        .filter(|b| at(b, &["set"]).is_none())
        .filter_map(|b| {
            let inner = match one(b) {
                Prop::Object(o) => o.values().next()?,
                _ => return None,
            };
            number(at(inner, &["cBhvr", "cTn", "dur"]))
        })
        .fold(None, |most: Option<f64>, d| {
            Some(most.map_or(d, |m| m.max(d)))
        })
}

/// One effect's time node no preset writes, as the `Kept` that holds it: its time node
/// without its number, start and build group. `None` when it is not an effect of the main
/// sequence or points at another time node by number.
fn keep_effect(ctn: &Prop) -> Option<Node> {
    let Prop::Object(o) = one(ctn) else {
        return None;
    };
    let start = match o.get("nodeType")? {
        Prop::String(s) if s == "clickEffect" => "onClick",
        Prop::String(s) if s == "withEffect" => "withPrevious",
        Prop::String(s) if s == "afterEffect" => "afterPrevious",
        _ => return None,
    };
    if refers_to_node(ctn) {
        return None;
    }
    let mut kept = o.clone();
    for k in ["id", "nodeType", "grpId"] {
        kept.remove(k);
    }
    let mut kept = Prop::Object(kept);
    unnumber(&mut kept);
    let mut props = BTreeMap::new();
    props.insert("effect".to_string(), obj([("cTn", kept)]));
    if start != "onClick" {
        props.insert("start".to_string(), text(start));
    }
    Some(node(KEPT, props, Vec::new()))
}

/// Whether a time node under `value` is pointed at by number (`tn`).
fn refers_to_node(value: &Prop) -> bool {
    match value {
        Prop::Object(o) => o.iter().any(|(k, v)| k == "tn" || refers_to_node(v)),
        Prop::List(items) => items.iter().any(refers_to_node),
        _ => false,
    }
}

/// Takes the number out of every time node under `value`.
fn unnumber(value: &mut Prop) {
    match value {
        Prop::Object(o) => {
            for (k, v) in o.iter_mut() {
                if k == "cTn" {
                    strip_id(v);
                }
                unnumber(v);
            }
        }
        Prop::List(items) => items.iter_mut().for_each(unnumber),
        _ => {}
    }
}

fn strip_id(value: &mut Prop) {
    match value {
        Prop::Object(o) => {
            o.remove("id");
        }
        Prop::List(items) => items.iter_mut().for_each(strip_id),
        _ => {}
    }
}

/// An effect's behaviours, each as an object naming its kind (`{ set: ... }`): the list of
/// choices a time node list of several kinds is read as, or the items of its one kind.
fn behaviours(list: &Prop) -> Option<Vec<Prop>> {
    let Prop::Object(kinds) = one(list) else {
        return None;
    };
    if let Some(choices) = kinds.get("choice") {
        return (kinds.len() == 1).then(|| self::list(choices).into_iter().cloned().collect());
    }
    let [(kind, items)] = kinds.iter().collect::<Vec<_>>()[..] else {
        return None;
    };
    Some(
        self::list(items)
            .into_iter()
            .map(|item| obj_of(kind, item.clone()))
            .collect(),
    )
}

fn obj_of(kind: &str, value: Prop) -> Prop {
    Prop::Object(BTreeMap::from([(kind.to_string(), value)]))
}

/// The first shape a behaviour targets.
fn first_target(value: &Prop) -> Option<String> {
    match value {
        Prop::Object(o) => {
            if let Some(Prop::String(spid)) = at(value, &["spTgt", "spid"]) {
                return Some(spid.clone());
            }
            o.values().find_map(first_target)
        }
        Prop::List(items) => items.iter().find_map(first_target),
        _ => None,
    }
}
