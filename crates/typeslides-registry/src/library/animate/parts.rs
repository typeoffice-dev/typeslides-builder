//! How an effect plays over its target's text: on the shape as one, or part by part, a part a
//! paragraph of the first level with the deeper ones after it, a word or a letter.

use std::collections::BTreeMap;

use super::super::{js, num, obj, text};
use super::nodes::{at, number, thousandths};
use super::props::{given, percent_of, stated_percent};
use typecore_registry::node::{Node, Prop};

/// The parts an effect plays its target's text by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    Paragraph,
    Word,
    Letter,
}

/// The `build` of an effect that plays on its target as one.
const OBJECT: &str = "object";

const NAMES: [(&str, Part); 3] = [
    ("paragraph", Part::Paragraph),
    ("word", Part::Word),
    ("letter", Part::Letter),
];

/// How long after a part the next one starts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Gap {
    Milliseconds(f64),
    /// A share of one part's pass, in thousandths of a percent.
    Share(f64),
}

impl Gap {
    /// The gap of words and letters whose effect states none: PowerPoint's tenth of the pass,
    /// and half a second where a pass takes no time.
    fn of_units(duration: f64) -> Self {
        match duration > 0.0 {
            true => Gap::Share(10_000.0),
            false => Gap::Milliseconds(500.0),
        }
    }

    /// The gap where a pass lasts `duration`, in milliseconds.
    pub fn milliseconds(self, duration: f64) -> f64 {
        match self {
            Gap::Milliseconds(ms) => ms,
            Gap::Share(share) => duration * share / 100_000.0,
        }
    }

    fn of(stated: &Prop) -> Result<Self, String> {
        let gap = match stated {
            Prop::Number(seconds) => Gap::Milliseconds(js::round(seconds * 1000.0)),
            Prop::String(_) => Gap::Share(percent_of(stated, "gap")?),
            other => {
                return Err(format!(
                    "gap is a number of seconds or a percent of the effect's duration, not {}",
                    js::string(other)
                ));
            }
        };
        match gap {
            Gap::Milliseconds(v) | Gap::Share(v) if v < 0.0 => Err("gap is at least 0".into()),
            _ => Ok(gap),
        }
    }

    fn stated(self) -> Prop {
        match self {
            Gap::Milliseconds(ms) => num(ms / 1000.0),
            Gap::Share(share) => stated_percent(share),
        }
    }
}

/// An effect played part by part. Paragraphs without a gap each start as the effect says; with
/// one, the first does and each of the others starts that long after the one before.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Parts {
    pub part: Part,
    pub gap: Option<Gap>,
}

impl Parts {
    /// What the effect call `n` states, `None` for one that plays on its target as one;
    /// `duration` is one pass, in milliseconds.
    pub fn of(n: &Node, duration: f64) -> Result<Option<Self>, String> {
        let part = match given(n, "build") {
            None => None,
            Some(Prop::String(s)) if s == OBJECT => None,
            Some(stated) => Some(
                NAMES
                    .iter()
                    .find(|(name, _)| matches!(stated, Prop::String(s) if s == name))
                    .ok_or_else(|| {
                        format!(
                            "build is object, paragraph, word or letter, not {}",
                            js::string(stated)
                        )
                    })?
                    .1,
            ),
        };
        let gap = given(n, "gap").map(Gap::of).transpose()?;
        let Some(part) = part else {
            return match gap {
                None => Ok(None),
                Some(_) => {
                    Err("gap stands between the parts of a build: state build beside it".into())
                }
            };
        };
        Ok(Some(Parts {
            part,
            gap: match part {
                Part::Paragraph => gap,
                Part::Word | Part::Letter => gap.or(Some(Gap::of_units(duration))),
            },
        }))
    }

    /// Writes the turns of words or letters onto an effect's time node; paragraphs are effects
    /// of their own ([`super::divide`]).
    pub fn write(&self, ctn: &mut BTreeMap<String, Prop>) {
        let kind = match self.part {
            Part::Paragraph => return,
            Part::Word => "wd",
            Part::Letter => "lt",
        };
        let interval = match self.gap {
            Some(Gap::Milliseconds(ms)) => ("tmAbs", obj([("val", num(ms))])),
            Some(Gap::Share(share)) => ("tmPct", obj([("val", num(share))])),
            None => ("tmAbs", obj([("val", num(0.0))])),
        };
        ctn.insert("iterate".into(), obj([("type", text(kind)), interval]));
    }

    /// The words or letters an effect's time node plays by; `None` where it plays on its target
    /// as one. The caller proves that writing it again gives the node.
    pub fn read(ctn: &BTreeMap<String, Prop>) -> Option<Self> {
        let part = match at(ctn.get("iterate")?, &["type"])? {
            Prop::String(kind) if kind == "wd" => Part::Word,
            Prop::String(kind) if kind == "lt" => Part::Letter,
            _ => return None,
        };
        Some(Parts {
            part,
            gap: interval_of(ctn),
        })
    }

    /// Puts it into an effect call's props, leaving out what the call takes unwritten;
    /// `duration` as [`Parts::of`] takes it.
    pub fn put(&self, duration: f64, props: &mut BTreeMap<String, Prop>) {
        let Some((name, _)) = NAMES.iter().find(|(_, part)| *part == self.part) else {
            return;
        };
        props.insert("build".into(), text(name));
        let own = match self.part {
            Part::Paragraph => None,
            Part::Word | Part::Letter => Some(Gap::of_units(duration)),
        };
        if let Some(gap) = self.gap.filter(|gap| Some(*gap) != own) {
            props.insert("gap".into(), gap.stated());
        }
    }
}

/// How long after a unit the next one starts in the time node `ctn` played by words or letters;
/// `None` for a node that plays as one.
pub(super) fn interval_of(ctn: &BTreeMap<String, Prop>) -> Option<Gap> {
    let iterate = ctn.get("iterate")?;
    match at(iterate, &["type"]) {
        Some(Prop::String(kind)) if kind != "el" => {}
        _ => return None,
    }
    let share = at(iterate, &["tmPct", "val"]).and_then(thousandths);
    Some(match share {
        Some(share) => Gap::Share(share),
        None => Gap::Milliseconds(number(at(iterate, &["tmAbs", "val"])).unwrap_or(0.0)),
    })
}
