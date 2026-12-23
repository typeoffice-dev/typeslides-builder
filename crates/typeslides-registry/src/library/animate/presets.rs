//! The effect components `Animate` takes that write one of PowerPoint's presets, each with the
//! behaviours PowerPoint writes for it (`testing/powerpoint-probes/effects`,
//! `testing/powerpoint-probes/effect-options`).

use super::own::{Own, Size, Takes};

/// `from` and PowerPoint's preset subtype for it.
pub(super) const FROM: &[(&str, f64)] =
    &[("top", 1.0), ("right", 2.0), ("bottom", 4.0), ("left", 8.0)];
/// `from` and the direction of the wipe filter, as PowerPoint writes it.
pub(super) const WIPE: &[(&str, &str)] = &[
    ("top", "up"),
    ("right", "right"),
    ("bottom", "down"),
    ("left", "left"),
];

/// One behaviour of a preset, in the order it is written.
#[derive(Clone, Copy)]
pub(super) enum Behaviour {
    Show,
    Hide,
    /// `animEffect` with its transition and filter; `None` takes the wipe filter of `from`.
    Filter(&'static str, Option<&'static str>),
    /// `anim` of an attribute from a value to a value, additive or not.
    Move(&'static str, Value, Value, bool),
    /// `anim` growing an attribute from zero.
    Grow(&'static str),
    /// Turns the target by the angle the call states.
    Turn,
    /// Takes the target to the size the call states, or through the sizes it lists.
    Resize,
    /// Makes the target as clear as the call states.
    Clear,
    /// Changes a colour to the one the call states; the text's where the second is true.
    Recolor(&'static str, bool),
    /// Gives an attribute a value for as long as the effect plays and holds.
    Give(&'static str, &'static str),
    /// Moves the target along the path the call states.
    Follow,
}

/// A value a `Move` takes, fixed or chosen by `from`.
#[derive(Clone, Copy)]
pub(super) enum Value {
    Fixed(&'static str),
    /// The fly-in start: the edge `from` names on this axis, else the shape's own place.
    FlyX,
    FlyY,
}

impl Value {
    pub(super) fn resolve(self, from: &str) -> String {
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

/// One preset an effect component writes.
pub(super) struct Preset {
    pub name: &'static str,
    /// PowerPoint's number of the preset within its class. A path states its own kind, and an
    /// effect that takes its target through sizes is none of PowerPoint's: 0, a custom one.
    pub id: f64,
    pub class: &'static str,
    /// Its subtype; an effect that comes from a side takes the side's instead.
    pub subtype: f64,
    /// How long a pass takes when the call does not say, in milliseconds; `None` where the
    /// effect then lasts until something ends it.
    pub duration: Option<f64>,
    /// The share of a pass it gathers speed over, and slows down over, when the call states
    /// neither, in thousandths of a percent.
    pub eased: f64,
    /// Whether its time node says that it holds its end.
    pub holds: bool,
    /// What the component takes of its own.
    pub takes: Takes,
    pub behaviours: &'static [Behaviour],
}

/// An effect that plays for half a second, on its shape as it is.
const PLAIN: Preset = Preset {
    name: "",
    id: 0.0,
    class: "entr",
    subtype: 0.0,
    duration: Some(500.0),
    eased: 0.0,
    holds: true,
    takes: Takes::Nothing,
    behaviours: &[],
};

/// An emphasis: two seconds.
const EMPHASIS: Preset = Preset {
    class: "emph",
    duration: Some(2000.0),
    ..PLAIN
};

pub(super) const PRESETS: &[Preset] = &[
    Preset {
        name: "Appear",
        id: 1.0,
        duration: Some(0.0),
        behaviours: &[Behaviour::Show],
        ..PLAIN
    },
    Preset {
        name: "Fade",
        id: 10.0,
        behaviours: &[Behaviour::Show, Behaviour::Filter("in", Some("fade"))],
        ..PLAIN
    },
    Preset {
        name: "FlyIn",
        id: 2.0,
        takes: Takes::Side,
        behaviours: &[
            Behaviour::Show,
            Behaviour::Move("ppt_x", Value::FlyX, Value::Fixed("#ppt_x"), true),
            Behaviour::Move("ppt_y", Value::FlyY, Value::Fixed("#ppt_y"), true),
        ],
        ..PLAIN
    },
    Preset {
        name: "Wipe",
        id: 22.0,
        takes: Takes::Side,
        behaviours: &[Behaviour::Show, Behaviour::Filter("in", None)],
        ..PLAIN
    },
    Preset {
        name: "Zoom",
        id: 23.0,
        subtype: 16.0,
        behaviours: &[
            Behaviour::Show,
            Behaviour::Grow("ppt_w"),
            Behaviour::Grow("ppt_h"),
        ],
        ..PLAIN
    },
    Preset {
        name: "Split",
        id: 16.0,
        subtype: 21.0,
        behaviours: &[
            Behaviour::Show,
            Behaviour::Filter("in", Some("barn(inVertical)")),
        ],
        ..PLAIN
    },
    Preset {
        name: "FloatIn",
        id: 42.0,
        duration: Some(1000.0),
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
        ..PLAIN
    },
    Preset {
        name: "FillColor",
        id: 1.0,
        subtype: 2.0,
        takes: Takes::Color,
        behaviours: &[
            Behaviour::Recolor("fillcolor", false),
            Behaviour::Give("fill.type", "solid"),
            Behaviour::Give("fill.on", "true"),
        ],
        ..EMPHASIS
    },
    Preset {
        name: "FontColor",
        id: 3.0,
        subtype: 2.0,
        takes: Takes::Color,
        behaviours: &[Behaviour::Recolor("style.color", true)],
        ..EMPHASIS
    },
    Preset {
        name: "GrowShrink",
        id: 6.0,
        takes: Takes::Size,
        behaviours: &[Behaviour::Resize],
        ..EMPHASIS
    },
    Preset {
        name: "LineColor",
        id: 7.0,
        subtype: 2.0,
        takes: Takes::Color,
        behaviours: &[
            Behaviour::Recolor("stroke.color", false),
            Behaviour::Give("stroke.on", "true"),
        ],
        ..EMPHASIS
    },
    Preset {
        name: "Spin",
        id: 8.0,
        takes: Takes::Turn,
        behaviours: &[Behaviour::Turn],
        ..EMPHASIS
    },
    Preset {
        name: "Transparency",
        id: 9.0,
        duration: None,
        holds: false,
        takes: Takes::Amount,
        behaviours: &[Behaviour::Clear],
        ..EMPHASIS
    },
    Preset {
        name: "FadeOut",
        id: 10.0,
        class: "exit",
        behaviours: &[Behaviour::Filter("out", Some("fade")), Behaviour::Hide],
        ..PLAIN
    },
    Preset {
        name: "MotionPath",
        class: "path",
        duration: Some(2000.0),
        eased: 50_000.0,
        takes: Takes::Path,
        behaviours: &[Behaviour::Follow],
        ..PLAIN
    },
];

impl Preset {
    /// The number a call of the component whose own value is `own` writes.
    pub fn id_of(&self, own: &Own) -> f64 {
        match own {
            Own::Path(path) => path.preset,
            Own::Size(Size::Keys(_)) => 0.0,
            _ => self.id,
        }
    }

    /// Whether the component writes the preset numbered `id`, `subtype` of `class`.
    pub fn writes(&self, class: &str, id: f64, subtype: f64) -> bool {
        self.class == class
            && match self.takes {
                Takes::Side => self.id == id,
                Takes::Path => self.subtype == subtype,
                Takes::Size => (self.id == id || id == 0.0) && self.subtype == subtype,
                _ => self.id == id && self.subtype == subtype,
            }
    }
}

/// One effect component `Animate` takes, as a gallery lists it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectPreset {
    /// The component's name.
    pub name: &'static str,
    /// PowerPoint's `presetClass`: `entr`, `emph`, `exit` or `path`.
    pub class: &'static str,
    /// PowerPoint's number of the preset within its class; `None` where the call says it (a
    /// path's kind) or its value does (a way through several sizes is none of PowerPoint's).
    pub number: Option<i64>,
    /// Whether the effect takes a `from` side.
    pub directional: bool,
    /// The prop it takes a value of its own in, if any: `from` for one that comes from a side.
    pub own: Option<&'static str>,
    /// The duration in seconds it plays for when its `duration` is not written, the one
    /// PowerPoint writes for the preset; `None` for one that then lasts until the slide ends.
    pub duration: Option<f64>,
}

/// The effect components `Animate` takes, by class, in the order the gallery lists them.
pub fn effect_presets() -> impl Iterator<Item = EffectPreset> {
    PRESETS.iter().map(|p| EffectPreset {
        name: p.name,
        class: p.class,
        number: match p.takes {
            Takes::Path | Takes::Size => None,
            _ => Some(p.id as i64),
        },
        directional: p.takes == Takes::Side,
        own: p.takes.prop(),
        duration: p.duration.map(|ms| ms / 1000.0),
    })
}
