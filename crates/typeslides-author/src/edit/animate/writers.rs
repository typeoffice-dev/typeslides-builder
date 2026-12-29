//! Which child of a slide's `Animate` writes each effect of the slide's timing.
//!
//! `Animate` writes its children's effects in their order: the slide's own sequence first, then
//! one for each shape whose click starts some, in the order those shapes come first. A child
//! that plays by paragraph writes an effect for each part of its text. The slide's other
//! components write effects of their own among them: a narration plays its recording as the
//! slide starts and shows its strokes, a picture with a sound or a video plays it on a click,
//! and a sound plays in the group its step begins with, before the parts of a text that start
//! after that.

use std::collections::BTreeMap;

use typecore_registry::Prop;
use typeslides_model::effects::{EffectClass, EffectRow};
use typeslides_registry::effect_presets;

use super::source::{AnimateSource, EffectSource, KEPT};
use super::value::EffectValue;

impl AnimateSource {
    /// The child that writes each of `rows`, the effects of the slide's timing in its order
    /// ([`slide_rows`](typeslides_model::effects::slide_rows)); none for an effect another
    /// component of the slide writes. `None` when the timing does not hold every child's
    /// effects where its place says, so that no row can be told to be a child's.
    pub fn writers(&self, rows: &[EffectRow]) -> Option<Vec<Option<usize>>> {
        let mut children = self.in_order()?.into_iter().peekable();
        let mut writers = Vec::with_capacity(rows.len());
        while let Some(row) = rows.get(writers.len()) {
            let child = children.next_if(|child| writes(&self.effects[*child], row));
            writers.push(child);
            let Some(child) = child else { continue };
            // A kept effect is one part of a text's.
            if self.effects[child].component == KEPT {
                continue;
            }
            while let Some(sounds) = sounds_before_next_part(&rows[writers.len()..], row) {
                writers.resize(writers.len() + sounds, None);
                writers.push(Some(child));
            }
        }
        children.next().is_none().then_some(writers)
    }

    /// The places of the effects in the order the slide's timing holds them; `None` when a
    /// trigger is computed, which names no sequence.
    fn in_order(&self) -> Option<Vec<usize>> {
        let computed = |effect: &EffectSource| matches!(effect.props.get("trigger"), Some(None));
        if self.effects.iter().any(computed) {
            return None;
        }
        let mut sequences: Vec<(Option<&EffectValue>, Vec<usize>)> = vec![(None, Vec::new())];
        for (place, effect) in self.effects.iter().enumerate() {
            let trigger = effect.trigger();
            match sequences.iter_mut().find(|(of, _)| *of == trigger) {
                Some((_, places)) => places.push(place),
                None => sequences.push((trigger, vec![place])),
            }
        }
        Some(
            sequences
                .into_iter()
                .flat_map(|(_, places)| places)
                .collect(),
        )
    }
}

/// The places among `effects` of the ones that play in the same sequence as the one at
/// `place`, in the order they play: the slide's own, or the one of its trigger.
pub fn sequence(effects: &[EffectSource], place: usize) -> Vec<usize> {
    let Some(effect) = effects.get(place) else {
        return Vec::new();
    };
    let trigger = effect.props.get("trigger");
    effects
        .iter()
        .enumerate()
        .filter(|(_, e)| e.props.get("trigger") == trigger)
        .map(|(place, _)| place)
        .collect()
}

/// How many sounds of the slide's other components play in `rows` before the next part of the text
/// `part` plays on; none where the text has no further part.
fn sounds_before_next_part(rows: &[EffectRow], part: &EffectRow) -> Option<usize> {
    let sounds = rows
        .iter()
        .take_while(|row| row.class == EffectClass::Media)
        .count();
    rows.get(sounds)?.continues(part).then_some(sounds)
}

/// Whether the effect written as `effect` is one the timing holds as `row`: of its class and
/// preset, in the slide's own sequence or in a triggered one.
fn writes(effect: &EffectSource, row: &EffectRow) -> bool {
    if effect.trigger().is_some() != row.trigger.is_some() {
        return false;
    }
    if effect.component == KEPT {
        return match kept_preset(effect) {
            Some((class, number)) => class == row.class && number == row.preset,
            // What it holds is computed: any effect but one that plays a picture's media.
            None => row.class != EffectClass::Media,
        };
    }
    effect_presets()
        .find(|p| p.name == effect.component)
        .is_some_and(|p| {
            EffectClass::named(p.class) == row.class
                && p.number.is_none_or(|number| row.preset == Some(number))
        })
}

/// The class and the preset of the time node a kept effect holds; `None` where it is computed.
fn kept_preset(effect: &EffectSource) -> Option<(EffectClass, Option<i64>)> {
    let Some(EffectValue::Data(Prop::Object(node))) = effect.props.get("effect")?.as_ref() else {
        return None;
    };
    let Prop::Object(ctn) = node.get("cTn")? else {
        return None;
    };
    Some((class_of(ctn), number_of(ctn)))
}

fn class_of(ctn: &BTreeMap<String, Prop>) -> EffectClass {
    match ctn.get("presetClass") {
        Some(Prop::String(class)) => EffectClass::named(class),
        _ => EffectClass::Other,
    }
}

fn number_of(ctn: &BTreeMap<String, Prop>) -> Option<i64> {
    match ctn.get("presetId") {
        Some(Prop::Number(number)) => Some(*number as i64),
        _ => None,
    }
}
