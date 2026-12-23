//! The behaviours an effect's time node holds, as PowerPoint writes them.

use std::collections::BTreeMap;

use super::super::{js, num, obj, text};
use super::nodes::delay_cond;
use super::own::{Own, Path, Size, times};
use super::presets::{Behaviour, WIPE};
use crate::convenience::color;
use typecore_registry::node::Prop;

/// A whole, in thousandths of a percent.
const WHOLE: f64 = 100_000.0;

/// What a behaviour is written for: its target, the value of its own the effect takes and how
/// long a pass lasts in milliseconds, `None` for one that lasts until something ends it.
pub(super) struct Of<'a> {
    pub target: &'a Prop,
    pub own: &'a Own,
    pub duration: Option<f64>,
}

impl Of<'_> {
    /// The behaviours `behaviour` writes.
    pub fn write(&self, behaviour: Behaviour) -> Result<Vec<Prop>, String> {
        let from = match self.own {
            Own::Side(side) => side,
            _ => "bottom",
        };
        let duration = self.duration.unwrap_or(0.0);
        Ok(vec![match behaviour {
            Behaviour::Show => self.visibility("visible", 0.0),
            Behaviour::Hide => self.visibility("hidden", (duration - 1.0).max(0.0)),
            Behaviour::Filter(transition, stated) => {
                let side = WIPE.iter().find(|(name, _)| *name == from);
                let through = match (stated, side) {
                    (Some(filter), _) => filter.to_string(),
                    (None, side) => format!("wipe({})", side.map_or("down", |(_, way)| way)),
                };
                obj([(
                    "animEffect",
                    obj([
                        ("transition", text(transition)),
                        ("filter", text(&through)),
                        (
                            "cBhvr",
                            self.common(obj([("dur", num(duration))]), &[], None),
                        ),
                    ]),
                )])
            }
            Behaviour::Move(attr, start, end, additive) => self.anim(
                attr,
                additive,
                vec![
                    (0.0, str_val(&start.resolve(from))),
                    (WHOLE, str_val(&end.resolve(from))),
                ],
            ),
            Behaviour::Grow(attr) => self.anim(
                attr,
                false,
                vec![
                    (0.0, obj([("fltVal", obj([("val", num(0.0))]))])),
                    (WHOLE, str_val(&format!("#{attr}"))),
                ],
            ),
            Behaviour::Turn => obj([(
                "animRot",
                obj([
                    (
                        "by",
                        match self.own {
                            Own::Turn(turn) => num(*turn),
                            _ => return Err("an effect that turns takes an angle".into()),
                        },
                    ),
                    ("cBhvr", self.common(self.held(), &["r"], None)),
                ]),
            )]),
            Behaviour::Resize => match self.own {
                Own::Size(Size::To([width, height])) => obj([(
                    "animScale",
                    obj([
                        ("cBhvr", self.common(self.held(), &[], None)),
                        ("by", obj([("x", num(*width)), ("y", num(*height))])),
                    ]),
                )]),
                Own::Size(Size::Keys(keys)) => {
                    return Ok(["ppt_w", "ppt_h"]
                        .into_iter()
                        .map(|attr| {
                            let keys = keys
                                .iter()
                                .map(|[at, size]| (*at, str_val(&times(attr, *size))));
                            self.anim(attr, false, keys.collect())
                        })
                        .collect());
                }
                _ => return Err("an effect that grows takes a size".into()),
            },
            Behaviour::Clear => return self.clear(),
            Behaviour::Recolor(attr, of_text) => obj([(
                "animClr",
                obj([
                    ("clrSpc", text("rgb")),
                    ("dir", text("cw")),
                    (
                        "cBhvr",
                        self.common(
                            self.held(),
                            &[attr],
                            of_text.then_some(("override", "childStyle")),
                        ),
                    ),
                    (
                        "to",
                        match self.own {
                            Own::Color(stated) => {
                                color(stated).map_err(|problem| problem.message().to_owned())?
                            }
                            _ => return Err("an effect that recolours takes a color".into()),
                        },
                    ),
                ]),
            )]),
            Behaviour::Give(attr, value) => self.set(self.held(), attr, value),
            Behaviour::Follow => match self.own {
                Own::Path(path) => self.motion(path),
                _ => return Err("an effect that moves takes a path".into()),
            },
        }])
    }

    /// A `cTn` that plays for the pass and holds its end.
    fn held(&self) -> Prop {
        obj([("dur", self.length()), ("fill", text("hold"))])
    }

    fn length(&self) -> Prop {
        self.duration.map_or_else(|| text("indefinite"), num)
    }

    /// What every behaviour states: its time node, its target, the attributes it changes and
    /// one more setting.
    fn common(&self, ctn: Prop, attributes: &[&str], setting: Option<(&str, &str)>) -> Prop {
        let mut out = BTreeMap::from([
            ("cTn".to_string(), ctn),
            ("tgtEl".to_string(), self.target.clone()),
        ]);
        if !attributes.is_empty() {
            let names = attributes.iter().map(|name| text(name)).collect();
            out.insert("attrNameLst".into(), obj([("attrName", Prop::List(names))]));
        }
        if let Some((name, value)) = setting {
            out.insert(name.into(), text(value));
        }
        Prop::Object(out)
    }

    /// Gives the attribute `attr` a value.
    fn set(&self, ctn: Prop, attr: &str, value: &str) -> Prop {
        obj([(
            "set",
            obj([
                ("cBhvr", self.common(ctn, &[attr], None)),
                ("to", str_val(value)),
            ]),
        )])
    }

    /// Shows or hides the target at `delay`.
    fn visibility(&self, value: &str, delay: f64) -> Prop {
        let ctn = obj([
            ("dur", num(1.0)),
            ("fill", text("hold")),
            ("stCondLst", delay_cond(num(delay))),
        ]);
        self.set(ctn, "style.visibility", value)
    }

    /// Takes the attribute `attr` through `keys`: the share of the pass in thousandths of a
    /// percent, and the value it then has.
    fn anim(&self, attr: &str, additive: bool, keys: Vec<(f64, Prop)>) -> Prop {
        let keys = keys
            .into_iter()
            .map(|(at, value)| obj([("tm", num(at)), ("val", value)]))
            .collect();
        obj([(
            "anim",
            obj([
                ("calcmode", text("lin")),
                ("valueType", text("num")),
                (
                    "cBhvr",
                    self.common(
                        self.held(),
                        &[attr],
                        additive.then_some(("additive", "base")),
                    ),
                ),
                ("tavLst", obj([("tav", Prop::List(keys))])),
            ]),
        )])
    }

    /// Makes the target as clear as the call states: the opacity of what it draws, and a picture
    /// of it shown at that opacity.
    fn clear(&self) -> Result<Vec<Prop>, String> {
        let Own::Amount(amount) = self.own else {
            return Err("an effect that makes its target clear takes an amount".into());
        };
        let shown = js::number(js::round(WHOLE - amount) / WHOLE);
        let ctn = || obj([("dur", self.length())]);
        Ok(vec![
            self.set(ctn(), "style.opacity", &shown),
            obj([(
                "animEffect",
                obj([
                    ("filter", text("image")),
                    ("prLst", text(&format!("opacity: {shown}"))),
                    ("cBhvr", self.common(ctn(), &[], Some(("rctx", "IE")))),
                ]),
            )]),
        ])
    }

    /// Moves the target along `path`.
    fn motion(&self, path: &Path) -> Prop {
        let mut out = BTreeMap::from([
            ("origin".to_string(), text("layout")),
            ("path".to_string(), text(&path.commands)),
            ("pathEditMode".to_string(), text("relative")),
            (
                "cBhvr".to_string(),
                self.common(self.held(), &["ppt_x", "ppt_y"], None),
            ),
        ]);
        for (name, mark) in path.mark_fields() {
            out.insert(name.into(), mark);
        }
        obj([("animMotion", Prop::Object(out))])
    }
}

fn str_val(v: &str) -> Prop {
    obj([("strVal", obj([("val", text(v))]))])
}
