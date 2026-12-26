//! What the behaviours of a timeline take to play: how many there are, and the values each goes
//! through at every position.

use super::iterate::MAX_COPIES;
use super::{Action, Behaviour, Value};
use crate::formula::Formula;

/// The most the behaviours on the lines of a slide's character ranges hold together, in the units
/// of [`weight`], each counted once a line. A range over the 2048 letters an effect is copied for,
/// each on a line of its own, comes to the bound at 512 values.
const MAX_WEIGHT: usize = 1 << 20;

/// How many characters of a text take one unit.
const CHARS: usize = 16;

/// Behaviours that play on a range line by line, and what they hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Copies {
    pub(crate) behaviours: usize,
    weight: usize,
}

impl Copies {
    /// These and `behaviour`, counted without a bound.
    pub(super) fn more(self, behaviour: &Behaviour) -> Self {
        Self {
            behaviours: self.behaviours.saturating_add(1),
            weight: self.weight.saturating_add(weight(behaviour)),
        }
    }

    /// These and `named` on each of `lines` lines; `None` when that is past what a slide plays on
    /// its lines.
    pub(crate) fn on_each(self, named: Self, lines: usize) -> Option<Self> {
        let on_all = |of: usize, one: usize| of.saturating_add(one.saturating_mul(lines));
        let sum = Self {
            behaviours: on_all(self.behaviours, named.behaviours),
            weight: on_all(self.weight, named.weight),
        };
        (sum.behaviours <= MAX_COPIES && sum.weight <= MAX_WEIGHT).then_some(sum)
    }
}

/// What a position goes through to play `behaviour`: one unit, and one for each value of its list,
/// each point of its path and each part of its formulas.
pub(crate) fn weight(behaviour: &Behaviour) -> usize {
    let of = |value: &Value| match value {
        Value::Formula(formula) => formula.parts(),
        Value::Text(text) => text.len() / CHARS,
        Value::Number(_) | Value::Colour(_) => 0,
    };
    1 + match &behaviour.action {
        Action::Set { value, .. } => of(value),
        Action::Animate { keys, .. } => keys
            .iter()
            .map(|key| 1 + of(&key.value) + key.formula.as_ref().map_or(0, Formula::parts))
            .sum(),
        Action::Motion { path, .. } => path.len(),
        Action::Filter { .. }
        | Action::Rotate { .. }
        | Action::Scale { .. }
        | Action::Colour { .. }
        | Action::Command(_)
        | Action::Nothing => 0,
    }
}
