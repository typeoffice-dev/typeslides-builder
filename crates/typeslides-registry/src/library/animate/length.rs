//! Where PowerPoint takes an effect to end, which says where the group an effect 「after the
//! previous one」 opens begins.

use typecore_registry::node::Prop;

use super::nodes::{at, children, ctn_of, number};

/// From the start of a time node's parent to the end PowerPoint counts for the node, in
/// milliseconds; `None` where the node plays until something else ends it.
///
/// A pass lasts as long as the node states, else until the last of its children ends; a
/// reversal plays it back, and each repeat plays all of that again. The node's speed and a
/// length stated for its repeats are not counted, though both move the moment it stops at
/// (`testing/powerpoint-probes/effect-options`).
pub(super) fn end(ctn: &Prop) -> Option<f64> {
    let delay = number(at(ctn, &["stCondLst", "cond", "delay"])).unwrap_or(0.0);
    Some(delay + passes(ctn)?)
}

fn passes(ctn: &Prop) -> Option<f64> {
    let pass = match at(ctn, &["dur"]) {
        Some(stated) => number(Some(stated))?,
        None => at(ctn, &["childTnLst"])
            .and_then(children)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(_, node)| ctn_of(node))
            .try_fold(0.0_f64, |last, child| Some(last.max(end(child)?)))?,
    };
    let there_and_back = match at(ctn, &["autoRev"]) {
        Some(Prop::Bool(true)) => 2.0 * pass,
        _ => pass,
    };
    let count = match at(ctn, &["repeatCount"]) {
        Some(stated) => number(Some(stated))? / 1000.0,
        None => 1.0,
    };
    // A count of 0 plays one pass.
    Some(match count > 0.0 {
        true => there_and_back * count,
        false => there_and_back,
    })
}
