//! The effect components `Animate` takes that write one of PowerPoint's presets, each with the
//! behaviours PowerPoint writes for it (`testing/powerpoint-probes/effects`).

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

/// Each preset: its name, ID, class, subtype (fixed, or `None` for the one of `from`),
/// default duration in milliseconds and behaviours.
pub(super) struct Preset {
    pub name: &'static str,
    pub id: f64,
    pub class: &'static str,
    pub subtype: Option<f64>,
    pub duration: f64,
    pub behaviours: &'static [Behaviour],
}

pub(super) const PRESETS: &[Preset] = &[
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
