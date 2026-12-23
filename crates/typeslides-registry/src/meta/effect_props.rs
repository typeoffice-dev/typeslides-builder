//! The props of the effects a slide's `Animate` takes.

use super::library::{NUMBER, STRING, advanced, optional, required};
use super::{DeckValues, PropMeta, TsType, Unit};

/// `repeat`: a number of plays, or what ends an effect that plays on.
const REPEAT: TsType = TsType::Union(&[
    NUMBER,
    TsType::Literals(&["untilNextClick", "untilSlideEnd"]),
]);

const PERCENT: TsType = TsType::Name("Percent");

const START: PropMeta = optional(
    "start",
    TsType::Name("EffectStart"),
    "When the effect starts; a first effect that starts with or after the previous one starts with the slide.",
)
.default("\"onClick\"");

const TRIGGER: PropMeta = optional(
    "trigger",
    STRING,
    "The key of the shape whose click starts the effect; the effects of one trigger play in a sequence of their own.",
)
.deck(DeckValues::ShapeKey);

/// What every effect takes.
pub(crate) const EFFECT_PROPS: &[PropMeta] = &[
    required(
        "target",
        STRING,
        "The key of the shape the effect plays on.",
    )
    .deck(DeckValues::ShapeKey),
    START,
    TRIGGER,
    optional("duration", NUMBER, "How long one pass of the effect plays.")
        .unit(Unit::Seconds)
        .range(Some(0.0), None),
    optional(
        "delay",
        NUMBER,
        "How long the effect waits after it starts.",
    )
    .unit(Unit::Seconds)
    .range(Some(0.0), None)
    .default("0"),
    optional(
        "repeat",
        REPEAT,
        "How many times the effect plays, or what ends it: the next click, or the end of the slide.",
    )
    .default("1"),
    advanced(
        "autoReverse",
        TsType::Name("boolean"),
        "Whether each pass plays back again after it.",
    )
    .default("false"),
    advanced(
        "rewind",
        TsType::Name("boolean"),
        "Whether the target goes back to its state before the effect once it has played.",
    )
    .default("false"),
    advanced(
        "accel",
        PERCENT,
        "The share of a pass over which the effect gathers speed; with decel at most 100%.",
    )
    .unit(Unit::Percent)
    .range(Some(0.0), Some(100.0))
    .default("\"0%\""),
    advanced(
        "decel",
        PERCENT,
        "The share of a pass over which the effect slows down.",
    )
    .unit(Unit::Percent)
    .range(Some(0.0), Some(100.0))
    .default("\"0%\""),
    advanced(
        "speed",
        PERCENT,
        "How fast the effect plays: \"200%\" takes half its time.",
    )
    .unit(Unit::Percent)
    .default("\"100%\""),
];

const DIRECTED: [PropMeta; EFFECT_PROPS.len() + 1] = {
    let mut props = [optional(
        "from",
        TsType::Name("Side"),
        "The side the target comes in from.",
    ); EFFECT_PROPS.len() + 1];
    let mut i = 0;
    while i < EFFECT_PROPS.len() {
        props[i] = EFFECT_PROPS[i];
        i += 1;
    }
    props
};

/// What an effect that comes from a side takes.
pub(super) const DIRECTED_EFFECT_PROPS: &[PropMeta] = &DIRECTED;

/// What a `Kept` takes: the effect as imported, and when it starts.
pub(super) const KEPT_PROPS: &[PropMeta] = &[
    required(
        "effect",
        TsType::Props("p:CT_TLTimeNodeParallel"),
        "The imported effect's time node, without its number, start and build group.",
    ),
    START,
    TRIGGER,
];
