//! How an effect's pass is played: how often, back again after it, how it gathers speed, how
//! fast, and whether the shape goes back to its state before the effect at the end. All of it
//! stands on the effect's own time node, beside its preset.

use std::collections::BTreeMap;

use super::super::{js, num, obj, text};
use super::nodes::{at, number, thousandths};
use typecore_registry::node::{Node, Prop};

/// `repeat` values that play the effect until something ends it.
const UNTIL_NEXT_CLICK: &str = "untilNextClick";
const UNTIL_SLIDE_END: &str = "untilSlideEnd";

/// A whole, in thousandths of a percent.
const WHOLE: f64 = 100_000.0;

/// How often an effect plays.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Repeat {
    Times(f64),
    UntilNextClick,
    UntilSlideEnd,
}

/// How an effect's pass is played. The percents are in thousandths, the unit the file states
/// them in.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Play {
    repeat: Repeat,
    auto_reverse: bool,
    rewind: bool,
    accel: f64,
    decel: f64,
    speed: f64,
}

/// A percent an effect's prop `name` states with its unit, in thousandths.
fn percent(n: &Node, name: &str) -> Result<Option<f64>, String> {
    match n.props.get(name) {
        None | Some(Prop::Null) => Ok(None),
        Some(Prop::String(s)) if s.trim_end().ends_with('%') => {
            thousandths(&Prop::String(s.clone()))
                .map(Some)
                .ok_or_else(|| format!("{name} is a percent such as \"50%\", not \"{s}\""))
        }
        Some(other) => Err(format!(
            "{name} is a percent such as \"50%\", not {}",
            js::string(other)
        )),
    }
}

/// A prop that is true or false, false where it is not written.
fn flag(n: &Node, name: &str) -> Result<bool, String> {
    match n.props.get(name) {
        None | Some(Prop::Null) => Ok(false),
        Some(Prop::Bool(b)) => Ok(*b),
        Some(other) => Err(format!(
            "{name} is true or false, not {}",
            js::string(other)
        )),
    }
}

impl Play {
    /// What the effect call `n` states.
    pub fn of(n: &Node) -> Result<Self, String> {
        let repeat = match n.props.get("repeat") {
            None | Some(Prop::Null) => Repeat::Times(1.0),
            Some(Prop::Number(times)) if times.is_finite() && *times > 0.0 => Repeat::Times(*times),
            Some(Prop::String(s)) if s == UNTIL_NEXT_CLICK => Repeat::UntilNextClick,
            Some(Prop::String(s)) if s == UNTIL_SLIDE_END => Repeat::UntilSlideEnd,
            Some(other) => {
                return Err(format!(
                    "repeat is a number of plays above 0, {UNTIL_NEXT_CLICK} or {UNTIL_SLIDE_END}, not {}",
                    js::string(other)
                ));
            }
        };
        let share = |name: &str| -> Result<f64, String> {
            let value = percent(n, name)?.unwrap_or(0.0);
            if !(0.0..=WHOLE).contains(&value) {
                return Err(format!("{name} is between 0% and 100% of the effect"));
            }
            Ok(value)
        };
        let accel = share("accel")?;
        let decel = share("decel")?;
        if accel + decel > WHOLE {
            return Err("accel and decel together are at most 100% of the effect".into());
        }
        let speed = percent(n, "speed")?.unwrap_or(WHOLE);
        if speed <= 0.0 {
            return Err("speed is above 0%".into());
        }
        Ok(Play {
            repeat,
            auto_reverse: flag(n, "autoReverse")?,
            rewind: flag(n, "rewind")?,
            accel,
            decel,
            speed,
        })
    }

    /// Writes it onto an effect's time node.
    pub fn write(&self, ctn: &mut BTreeMap<String, Prop>) {
        let mut put = |name: &str, value: Prop| {
            ctn.insert(name.to_string(), value);
        };
        put("fill", text(if self.rewind { "remove" } else { "hold" }));
        match self.repeat {
            Repeat::Times(times) => {
                if times != 1.0 {
                    put("repeatCount", num(js::round(times * 1000.0)));
                }
            }
            Repeat::UntilSlideEnd => put("repeatCount", text("indefinite")),
            Repeat::UntilNextClick => {
                put("repeatCount", text("indefinite"));
                put("endCondLst", next_click());
            }
        }
        if self.auto_reverse {
            put("autoRev", Prop::Bool(true));
        }
        for (name, value, none) in [
            ("accel", self.accel, 0.0),
            ("decel", self.decel, 0.0),
            ("spd", self.speed, WHOLE),
        ] {
            if value != none {
                put(name, num(value));
            }
        }
    }

    /// What an effect's time node states of it; the caller proves that writing it again gives
    /// the node.
    pub fn read(ctn: &Prop) -> Self {
        let percent =
            |name: &str, none: f64| at(ctn, &[name]).and_then(thousandths).unwrap_or(none);
        let repeat = match at(ctn, &["repeatCount"]) {
            None => Repeat::Times(1.0),
            Some(Prop::String(s)) if s == "indefinite" => match at(ctn, &["endCondLst"]) {
                Some(_) => Repeat::UntilNextClick,
                None => Repeat::UntilSlideEnd,
            },
            count => Repeat::Times(number(count).unwrap_or(1000.0) / 1000.0),
        };
        Play {
            repeat,
            auto_reverse: at(ctn, &["autoRev"]) == Some(&Prop::Bool(true)),
            rewind: matches!(at(ctn, &["fill"]), Some(Prop::String(s)) if s == "remove"),
            accel: percent("accel", 0.0),
            decel: percent("decel", 0.0),
            speed: percent("spd", WHOLE),
        }
    }

    /// Puts it into an effect call's props, leaving out what the call takes unwritten.
    pub fn put(&self, props: &mut BTreeMap<String, Prop>) {
        let mut put = |name: &str, value: Prop| {
            props.insert(name.to_string(), value);
        };
        match self.repeat {
            Repeat::Times(1.0) => {}
            Repeat::Times(times) => put("repeat", num(times)),
            Repeat::UntilNextClick => put("repeat", text(UNTIL_NEXT_CLICK)),
            Repeat::UntilSlideEnd => put("repeat", text(UNTIL_SLIDE_END)),
        }
        for (name, set) in [("autoReverse", self.auto_reverse), ("rewind", self.rewind)] {
            if set {
                put(name, Prop::Bool(true));
            }
        }
        for (name, value, none) in [
            ("accel", self.accel, 0.0),
            ("decel", self.decel, 0.0),
            ("speed", self.speed, WHOLE),
        ] {
            if value != none {
                put(name, text(&format!("{}%", js::number(value / 1000.0))));
            }
        }
    }
}

/// The end condition of an effect that plays until the next click: the click that starts the
/// step after it.
fn next_click() -> Prop {
    obj([(
        "cond",
        obj([
            ("evt", text("onNext")),
            ("delay", num(0.0)),
            ("tgtEl", obj([("sldTgt", Prop::Bool(true))])),
        ]),
    )])
}
