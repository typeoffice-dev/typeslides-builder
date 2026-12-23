//! Where PowerPoint takes an effect to end, which says where the group an effect 「after the
//! previous one」 opens begins.

use typecore_registry::node::Prop;
use typeslides_model::plays::{Plays, pass_in_turns};

use super::nodes::{at, children, ctn_of, number, one};
use super::parts::interval_of;

/// From the start of a time node's parent to the end PowerPoint counts for the node, in
/// milliseconds; `None` where the node plays until something else ends it.
///
/// A pass lasts as long as the node states, else until the last of its children ends; words and
/// letters played in `turns` add the steps between their starts. How its passes count is
/// [`Plays`]' to say.
pub(super) fn end(ctn: &Prop, turns: usize) -> Option<f64> {
    let delay = number(at(ctn, &["stCondLst", "cond", "delay"])).unwrap_or(0.0);
    Some(delay + passes(ctn, turns)?)
}

fn passes(ctn: &Prop, turns: usize) -> Option<f64> {
    let play = match at(ctn, &["dur"]) {
        Some(stated) => number(Some(stated))?,
        None => at(ctn, &["childTnLst"])
            .and_then(children)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(_, node)| ctn_of(node))
            .try_fold(0.0_f64, |last, child| Some(last.max(end(child, 1)?)))?,
    };
    let interval = match one(ctn) {
        Prop::Object(o) => interval_of(o).map_or(0.0, |gap| gap.milliseconds(play)),
        _ => 0.0,
    };
    let plays = Plays {
        back: matches!(at(ctn, &["autoRev"]), Some(Prop::Bool(true))),
        count: match at(ctn, &["repeatCount"]) {
            Some(stated) => number(Some(stated)).map(|thousandths| thousandths / 1000.0),
            None => Some(1.0),
        },
    };
    Some(pass_in_turns(play, interval, turns) * plays.passes()?)
}
