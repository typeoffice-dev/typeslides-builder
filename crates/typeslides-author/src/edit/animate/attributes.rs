//! The attributes of an effect written on other effects: what it does, and when and how long it
//! plays.

use typeslides_registry::effect_presets;

use super::change::EffectChange;
use super::copy::EffectCopy;
use super::source::{EffectSource, KEPT};
use super::value::EffectValue;

/// The props that say how long a pass is and how it runs through it.
const LENGTH: &[&str] = &["duration", "accel", "decel", "speed"];

/// The props that say how often it plays and how it leaves.
const REPEAT: &[&str] = &["repeat", "autoReverse", "rewind"];

/// The props that say where an effect belongs, which stay the effect's own.
const PLACE: &[&str] = &["target", "trigger"];

/// Which attributes of an effect are written on others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Attributes {
    /// The component and its options.
    pub effect: bool,
    pub start: bool,
    pub delay: bool,
    pub length: bool,
    pub repeat: bool,
}

/// Why attributes cannot be written on the effect at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// It is kept as imported.
    Kept(usize),
    /// The source computes a prop they change.
    Computed(usize),
    /// The effect they are of plays until the slide ends, which this one cannot be told to.
    NoLength(usize),
}

/// The seconds a pass of `component` lasts when none are written.
fn stated(component: &str) -> Option<f64> {
    let preset = effect_presets().find(|preset| preset.name == component);
    preset.and_then(|preset| preset.duration)
}

impl EffectCopy {
    /// The value it writes for `name`.
    #[must_use]
    pub fn value(&self, name: &str) -> Option<&EffectValue> {
        let found = self.props.iter().find(|(prop, _)| prop == name);
        found.map(|(_, value)| value)
    }

    /// The change that writes `attributes` of this effect on the effects `on`, each with its place.
    ///
    /// # Errors
    ///
    /// The first effect that cannot take them.
    pub fn attributes_on<'a>(
        &self,
        on: impl IntoIterator<Item = (usize, &'a EffectSource)>,
        attributes: Attributes,
    ) -> Result<EffectChange, Unfit> {
        let mut change = EffectChange::default();
        for (place, effect) in on {
            if effect.component == KEPT {
                return Err(Unfit::Kept(place));
            }
            if attributes.effect && effect.component != self.component {
                change.kinds.push((place, self.component.clone()));
            }
            for (name, value) in self.written_on(place, effect, attributes)? {
                match effect.props.get(&name) {
                    Some(None) => return Err(Unfit::Computed(place)),
                    Some(was) if *was == value => {}
                    None if value.is_none() => {}
                    _ => change.sets.push((place, name, value)),
                }
            }
        }
        Ok(change)
    }

    /// The props `attributes` give `effect`, each with its value, none for one left unwritten.
    fn written_on(
        &self,
        place: usize,
        effect: &EffectSource,
        attributes: Attributes,
    ) -> Result<Vec<(String, Option<EffectValue>)>, Unfit> {
        let mut props: Vec<(String, Option<EffectValue>)> = Vec::new();
        let mut take = |name: &str| props.push((name.to_owned(), self.value(name).cloned()));
        if attributes.effect {
            let own = |name: &str| {
                let timed = ["start", "delay"].contains(&name);
                !timed && ![PLACE, LENGTH, REPEAT].iter().any(|of| of.contains(&name))
            };
            let mut names: Vec<&str> = self.props.iter().map(|(name, _)| name.as_str()).collect();
            names.extend(effect.props.keys().map(String::as_str));
            names.sort_unstable();
            names.dedup();
            names
                .into_iter()
                .filter(|name| own(name))
                .for_each(&mut take);
        }
        if attributes.start {
            take("start");
        }
        if attributes.delay {
            take("delay");
        }
        if attributes.repeat {
            REPEAT.iter().copied().for_each(&mut take);
        }
        if attributes.length {
            LENGTH[1..].iter().copied().for_each(&mut take);
        }
        // What a pass lasts unwritten goes by the component, so it is written where the two differ.
        let becomes = match attributes.effect {
            true => &self.component,
            false => &effect.component,
        };
        let unwritten = !effect.props.iter().any(|(name, _)| name == "duration");
        let from = match attributes.length {
            true => Some((self.value("duration"), &self.component)),
            false if unwritten => Some((None, &effect.component)),
            false => None,
        };
        if let Some((written, component)) = from {
            let value = match written {
                Some(value) => Some(value.clone()),
                None if stated(component) == stated(becomes) => None,
                None => {
                    let seconds = stated(component).ok_or(Unfit::NoLength(place))?;
                    Some(EffectValue::Number(seconds))
                }
            };
            props.push(("duration".to_owned(), value));
        }
        Ok(props)
    }
}
