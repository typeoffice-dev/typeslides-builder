//! How long an effect lasts, which says where the group an effect 「after the previous one」
//! opens begins.

use typecore_registry::node::Prop;

use super::nodes::{at, children, ctn_of, number, thousandths};

/// From the start of a time node's parent to the node's end, in milliseconds; `None` where the
/// node plays until something else ends it.
///
/// A play lasts as long as the node states, else until the last of its children ends. A
/// reversal plays it back, repeats play all of that again, and the node's speed runs over the
/// whole of it; its own delay stays outside (`testing/powerpoint-probes/time-dials`).
pub(super) fn end(ctn: &Prop) -> Option<f64> {
    let delay = number(at(ctn, &["stCondLst", "cond", "delay"])).unwrap_or(0.0);
    Some(delay + run(ctn)?)
}

fn run(ctn: &Prop) -> Option<f64> {
    let play = match at(ctn, &["dur"]) {
        Some(stated) => number(Some(stated))?,
        None => at(ctn, &["childTnLst"])
            .and_then(children)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(_, node)| ctn_of(node))
            .try_fold(0.0_f64, |last, child| Some(last.max(end(child)?)))?,
    };
    let there_and_back = match at(ctn, &["autoRev"]) {
        Some(Prop::Bool(true)) => 2.0 * play,
        _ => play,
    };
    let total = match (at(ctn, &["repeatCount"]), at(ctn, &["repeatDur"])) {
        (None, None) => there_and_back,
        (None, length) => number(length)?,
        (count, None) => there_and_back * number(count)? / 1000.0,
        (count, length) => {
            let plays = number(count).map(|n| there_and_back * n / 1000.0);
            match (plays, number(length)) {
                (Some(plays), Some(length)) => plays.min(length),
                (plays, length) => plays.or(length)?,
            }
        }
    };
    let speed = at(ctn, &["spd"]).and_then(thousandths).unwrap_or(100_000.0);
    // A node that stands still or runs backwards keeps the length its children state.
    Some(if speed > 0.0 {
        total * 100_000.0 / speed
    } else {
        total
    })
}
