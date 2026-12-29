//! The sequences an effect plays in and the steps and groups that hold it, as PowerPoint
//! writes them (`testing/powerpoint-probes/effects`, `testing/powerpoint-probes/effect-options`).

use std::collections::BTreeMap;

use super::super::{num, obj, text};
use super::nodes::delay_cond;
use super::trigger::Trigger;
use typecore_registry::node::Prop;

/// The number of the main sequence's time node: the root is the first, its first child the
/// second.
const MAIN_ID: f64 = 2.0;

/// A container that holds its end: a step of a sequence, or a group of a step.
pub(crate) fn hold(conds: Prop, par: Vec<Prop>) -> Prop {
    held(None, conds, par)
}

/// [`hold`], stating its kind (`nodeType`) where `kind` names one.
pub(super) fn held(kind: Option<&str>, conds: Prop, par: Vec<Prop>) -> Prop {
    let mut ctn = BTreeMap::from([
        ("fill".to_string(), text("hold")),
        ("stCondLst".to_string(), conds),
        ("childTnLst".to_string(), obj([("par", Prop::List(par))])),
    ]);
    if let Some(kind) = kind {
        ctn.insert("nodeType".to_string(), text(kind));
    }
    obj([("cTn", Prop::Object(ctn))])
}

/// The start of a step that waits for a click.
pub(super) fn on_click() -> Prop {
    delay_cond(text("indefinite"))
}

/// The start of a step of the main sequence that begins with the slide: it waits for a click
/// like the others and also begins with the sequence (PowerPoint's own form of an effect that
/// starts first with or after the previous one).
pub(super) fn with_slide() -> Prop {
    obj([(
        "cond",
        Prop::List(vec![
            obj([("delay", text("indefinite"))]),
            obj([
                ("evt", text("onBegin")),
                ("delay", num(0.0)),
                ("tn", obj([("val", num(MAIN_ID))])),
            ]),
        ]),
    )])
}

/// The slide's main sequence.
pub(super) fn main_sequence(steps: Vec<Prop>) -> Prop {
    let slide = |event: &str| {
        obj([(
            "cond",
            obj([
                ("evt", text(event)),
                ("delay", num(0.0)),
                ("tgtEl", obj([("sldTgt", Prop::Bool(true))])),
            ]),
        )])
    };
    obj([
        ("concurrent", Prop::Bool(true)),
        ("nextAc", text("seek")),
        (
            "cTn",
            obj([
                ("dur", text("indefinite")),
                ("nodeType", text("mainSeq")),
                ("childTnLst", obj([("par", Prop::List(steps))])),
            ]),
        ),
        ("prevCondLst", slide("onPrev")),
        ("nextCondLst", slide("onNext")),
    ])
}

/// The sequence `trigger` plays.
pub(crate) fn triggered_sequence(trigger: &Trigger, steps: Vec<Prop>) -> Prop {
    obj([
        ("concurrent", Prop::Bool(true)),
        ("nextAc", text("seek")),
        (
            "cTn",
            obj([
                ("restart", text("whenNotActive")),
                ("fill", text("hold")),
                ("evtFilter", text("cancelBubble")),
                ("nodeType", text("interactiveSeq")),
                ("stCondLst", trigger.conds()),
                (
                    "endSync",
                    obj([
                        ("evt", text("end")),
                        ("delay", num(0.0)),
                        ("rtn", obj([("val", text("all"))])),
                    ]),
                ),
                ("childTnLst", obj([("par", Prop::List(steps))])),
            ]),
        ),
        ("nextCondLst", trigger.conds()),
    ])
}
