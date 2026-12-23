//! The props of the effects a slide's `Animate` takes.

use super::library::{NUMBER, STRING, advanced, field, optional, required};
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

/// What an effect that plays over its target's text takes beside them.
pub(crate) const BUILD_PROPS: &[PropMeta] = &[
    optional(
        "build",
        TsType::Literals(&["object", "paragraph", "word", "letter"]),
        "What the effect plays over: the target as one, or its text part by part. Paragraphs start one by one as start says, or a gap apart.",
    )
    .default("\"object\""),
    advanced(
        "gap",
        TsType::Union(&[NUMBER, PERCENT]),
        "How long after a part of the build the next one starts, in seconds or as a share of the duration; words and letters take 10% unwritten.",
    )
    .unit(Unit::Seconds)
    .range(Some(0.0), None),
];

/// The props of `lists`, one list after another, `N` in all.
const fn joined<const N: usize>(lists: &[&[PropMeta]]) -> [PropMeta; N] {
    let mut out = [EFFECT_PROPS[0]; N];
    let (mut list, mut at) = (0, 0);
    while list < lists.len() {
        let mut i = 0;
        while i < lists[list].len() {
            out[at] = lists[list][i];
            i += 1;
            at += 1;
        }
        list += 1;
    }
    assert!(at == N, "N is the number of props");
    out
}

/// The props of an effect that plays over text, with `$own` between.
macro_rules! over_text {
    ($($own:expr),*) => {
        &joined::<{ EFFECT_PROPS.len() + <[PropMeta]>::len(&[$($own),*]) + BUILD_PROPS.len() }>(&[
            EFFECT_PROPS,
            &[$($own),*],
            BUILD_PROPS,
        ])
    };
}

const FROM: PropMeta = optional(
    "from",
    TsType::Name("Side"),
    "The side the target comes in from.",
)
.default("\"bottom\"");

const COLOR: PropMeta = optional(
    "color",
    TsType::Name("Color"),
    "The colour the target changes to.",
)
.default("{ scheme: \"accent2\" }");

const BY: PropMeta = optional(
    "by",
    TsType::Name("Angle"),
    "How far the target turns, clockwise; a negative angle turns it back.",
)
.unit(Unit::Angle)
.default("\"360deg\"");

const SIZE: PropMeta = optional(
    "size",
    TsType::Union(&[
        PERCENT,
        TsType::Object(&[field("width", true, PERCENT), field("height", true, PERCENT)]),
        TsType::Array(&TsType::Object(&[
            field("at", false, PERCENT),
            field("size", false, PERCENT),
        ])),
    ]),
    "How large the target becomes against its own size: both sides alike, each side on its own, or the size at each moment of a pass (at, a share of its duration).",
)
.unit(Unit::Percent)
.default("\"150%\"");

const AMOUNT: PropMeta = optional("amount", PERCENT, "How see-through the target becomes.")
    .unit(Unit::Percent)
    .range(Some(0.0), Some(100.0))
    .default("\"50%\"");

const PATH: PropMeta = optional(
    "path",
    STRING,
    "The path the target moves along from where it stands: M, L, C and Z with points in shares of the slide's width and height, E at the end of an open path.",
)
.default("\"M 0 0 L 0 0.25 E\"");

const PATH_PRESET: PropMeta = advanced(
    "preset",
    NUMBER,
    "PowerPoint's number of the kind of path, as an import reads it; 0 is a path drawn by hand.",
);

const PATH_MARKS: PropMeta = advanced(
    "marks",
    TsType::Object(&[
        field("points", true, STRING),
        field("angle", true, TsType::Name("Angle")),
        field(
            "center",
            true,
            TsType::Object(&[field("x", false, PERCENT), field("y", false, PERCENT)]),
        ),
    ]),
    "What PowerPoint keeps for editing the path, as an import reads it; a path changed by hand states none.",
);

/// What an effect that plays over text and takes nothing of its own takes.
pub(super) const TEXT_EFFECT_PROPS: &[PropMeta] = over_text!();

/// What an effect that comes from a side takes.
pub(super) const DIRECTED_EFFECT_PROPS: &[PropMeta] = over_text!(FROM);

/// What an effect that changes the colour of the target's text takes.
pub(super) const TEXT_COLOR_PROPS: &[PropMeta] = over_text!(COLOR);

/// What an effect that turns its target takes.
pub(super) const SPIN_PROPS: &[PropMeta] = over_text!(BY);

/// What an effect that grows its target takes.
pub(super) const GROW_PROPS: &[PropMeta] = over_text!(SIZE);

/// What an effect that makes its target see-through takes.
pub(super) const TRANSPARENCY_PROPS: &[PropMeta] = over_text!(AMOUNT);

/// What an effect that moves its target along a path takes.
pub(super) const MOTION_PATH_PROPS: &[PropMeta] = over_text!(PATH, PATH_PRESET, PATH_MARKS);

/// What an effect that changes the colour of the target's own fill or line takes: it plays on the
/// target as one.
pub(super) const SHAPE_COLOR_PROPS: &[PropMeta] =
    &joined::<{ EFFECT_PROPS.len() + 1 }>(&[EFFECT_PROPS, &[COLOR]]);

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
