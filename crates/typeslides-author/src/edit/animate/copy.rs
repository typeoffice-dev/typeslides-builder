//! Effects copied from a slide and written again among the effects of the same slide or another.

use std::collections::BTreeSet;

use typecore_author::edit::{EditError, Patch, fail, import_name, insert_child, whole_lines};
use typecore_registry::Source;
use typeslides_registry::effect_presets;

use super::source::{EffectSource, KEPT, Written, animate_source, module_of, slide_element};
use super::value::EffectValue;
use super::{apply, diff, effect_at, keyed};
use crate::{RUNTIME_SOURCE, is_component_source};

/// The prop that names the shape an effect is of.
const TARGET: &str = "target";

/// An effect as it is written again: its component and the props it writes, the shape it is of
/// among them where it stays that shape's.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectCopy {
    pub component: String,
    pub props: Vec<(String, EffectValue)>,
}

/// Which shape copied effects are of where they are written again.
#[derive(Debug, Clone, PartialEq)]
pub enum PastedOn {
    /// The ones they were of: the slide has them.
    Own,
    /// The shape of this key.
    Key(String),
    /// The element written here, which is given a key when it has none.
    Written(Source),
}

impl EffectSource {
    /// The effect as it can be written again beside its own; none for one kept as imported, whose
    /// time node names what stands on its own slide, and for one with a prop the source computes
    /// or takes from elsewhere.
    #[must_use]
    pub fn copied(&self) -> Option<EffectCopy> {
        self.copied_without(&[])
    }

    /// The effect as another shape takes it, in the slide's own order: without its target and
    /// its trigger, which the source may compute.
    #[must_use]
    pub fn copied_for_another(&self) -> Option<EffectCopy> {
        self.copied_without(&["target", "trigger"])
    }

    fn copied_without(&self, left: &[&str]) -> Option<EffectCopy> {
        if self.component == KEPT || self.spread {
            return None;
        }
        let taken = self.props.iter();
        let props = taken
            .filter(|(name, _)| !left.contains(&name.as_str()))
            .map(|(name, value)| Some((name.clone(), value.clone()?)))
            .collect::<Option<Vec<_>>>()?;
        Some(EffectCopy {
            component: self.component.clone(),
            props,
        })
    }
}

impl EffectCopy {
    /// The element that writes it, for the shape keyed `target` when that is not its own.
    fn element(&self, target: Option<&str>) -> Result<String, EditError> {
        if !effect_presets().any(|preset| preset.name == self.component) {
            return fail(format!("{} is not an effect component", self.component));
        }
        if target.is_none() && !self.props.iter().any(|(name, _)| name == TARGET) {
            return fail(format!("the {} copied names no shape", self.component));
        }
        Ok(self.written(target))
    }

    /// The element that writes it, as text.
    #[must_use]
    pub fn tsx(&self) -> String {
        self.written(None)
    }

    /// The shape it is of is written first.
    fn written(&self, target: Option<&str>) -> String {
        let (own, others): (Vec<_>, Vec<_>) =
            self.props.iter().partition(|(name, _)| name == TARGET);
        let given = target.map(|key| EffectValue::Text(key.to_string()));
        let target = given.as_ref().or(own.first().map(|(_, value)| value));
        let mut tsx = format!("<{}", self.component);
        let target = target.map(|value| (TARGET, value)).into_iter();
        for (name, value) in target.chain(others.into_iter().map(|(name, v)| (name.as_str(), v))) {
            tsx.push(' ');
            tsx.push_str(&value.attribute(name));
        }
        tsx.push_str(" />");
        tsx
    }
}

/// Writes `effects` at `index` of the slide's `Animate` (last for none), in the order they stand,
/// for the shape `on` says and in place of the effects `replaced`, writing `Animate` as the slide's
/// last child when it has none. One patch.
///
/// # Errors
///
/// A place that is not among the effects, an effect that is of no effect component or names no
/// shape, and a shape that is not written inside the slide element.
pub fn paste_effects(
    path: &str,
    source: &str,
    slide: &Source,
    index: Option<usize>,
    replaced: &[usize],
    effects: &[EffectCopy],
    on: &PastedOn,
) -> Result<Vec<Patch>, EditError> {
    let key = match on {
        PastedOn::Own => None,
        PastedOn::Key(key) => Some(key.clone()),
        PastedOn::Written(shape) => {
            let (keyed, key) = keyed(path, source, slide, shape)?;
            let on = PastedOn::Key(key);
            let patches = paste_effects(path, &keyed, slide, index, replaced, effects, &on)?;
            return Ok(diff(path, source, &apply(&keyed, &patches)));
        }
    };
    let elements = effects
        .iter()
        .map(|effect| effect.element(key.as_deref()))
        .collect::<Result<Vec<_>, _>>()?;
    if elements.is_empty() {
        return Ok(Vec::new());
    }
    let mut names: Vec<&str> = effects.iter().map(|e| e.component.as_str()).collect();
    let mut pasted = source.to_string();
    match animate_source(path, source, slide)? {
        Some(animate) => {
            let at = index.unwrap_or(animate.effects.len());
            if at > animate.effects.len() {
                return fail(format!("{path}: no place {at} among the effects"));
            }
            for &place in replaced {
                effect_at(path, &animate, place)?;
            }
            // The one at a place pushes the ones after it on, so the last goes in first.
            for element in elements.iter().rev() {
                let start = animate.range.start;
                let patch = insert_child(path, &pasted, start, Some(at), element)?;
                pasted = apply(&pasted, &[patch]);
            }
            let places = replaced.iter().map(|&place| match place < at {
                true => place,
                false => place + elements.len(),
            });
            pasted = without(path, &pasted, slide, &places.collect())?;
        }
        None => {
            if let Some(place) = replaced.first() {
                return fail(format!("{path}: the slide writes no effect {place}"));
            }
            names.push("Animate");
            let module = module_of(path, source)?;
            let slide = slide_element(&module, slide)?;
            let written = format!("<Animate>\n  {}\n</Animate>", elements.join("\n  "));
            let patch = insert_child(path, source, slide.range.start, None, &written)?;
            pasted = apply(&pasted, &[patch]);
        }
    }
    names.sort_unstable();
    names.dedup();
    for name in names {
        let import = import_name(path, &pasted, name, RUNTIME_SOURCE, &is_component_source)?;
        if let Some(import) = import {
            pasted = apply(&pasted, &[import]);
        }
    }
    Ok(diff(path, source, &pasted))
}

/// `source` without the effects at `places` of the slide's `Animate`, which holds others.
fn without(
    path: &str,
    source: &str,
    slide: &Source,
    places: &BTreeSet<usize>,
) -> Result<String, EditError> {
    if places.is_empty() {
        return Ok(source.to_string());
    }
    let animate = Written::required(path, source, slide)?.animate;
    let taken = places.iter().map(|&place| {
        let effect = effect_at(path, &animate, place)?;
        Ok(Patch::new(path, whole_lines(source, &effect.range), ""))
    });
    Ok(apply(source, &taken.collect::<Result<Vec<_>, _>>()?))
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use typecore_author::position;

    use super::super::{EffectEdit, edit_effects};
    use super::*;

    const SLIDE: &str = "import { Animate, Fade, FlyIn, Wipe } from \"@typeslides/components\";\nexport default (\n  <Slide key=\"a\">\n    <Shape key=\"one\" />\n    <Shape key=\"two\" />\n    <Animate>\n      <Fade target=\"one\" trigger=\"two\" repeat={2} />\n      <FlyIn target=\"two\" start=\"withPrevious\" from=\"left\" />\n      <Wipe target=\"one\" start=\"afterPrevious\" duration={2} />\n    </Animate>\n  </Slide>\n);\n";
    const PLAIN: &str =
        "export default (\n  <Slide key=\"a\">\n    <Shape key=\"one\" />\n  </Slide>\n);\n";

    /// Where the first `tag` of `source` starts.
    fn at(source: &str, tag: &str) -> Source {
        let (line, column) = position(source, source.find(tag).unwrap());
        Source {
            file: "deck.tsx".into(),
            line,
            column,
            end_line: line,
            end_column: column,
        }
    }

    fn copies(source: &str, effects: Range<usize>) -> Vec<EffectCopy> {
        let animate = animate_source("deck.tsx", source, &at(source, "<Slide"))
            .unwrap()
            .unwrap();
        animate.effects[effects]
            .iter()
            .map(|effect| effect.copied_for_another().unwrap())
            .collect()
    }

    /// `source` with `copied` written for the shape keyed `target`.
    fn copied_onto(source: &str, copied: &[EffectCopy], target: &str) -> String {
        in_place_of(source, &[], copied, target)
    }

    /// `source` with `copied` written for the shape keyed `target`, last and in place of `replaced`.
    fn in_place_of(
        source: &str,
        replaced: &[usize],
        copied: &[EffectCopy],
        target: &str,
    ) -> String {
        placed(source, None, replaced, copied, target).unwrap()
    }

    /// The same at `index` of the effects.
    fn placed(
        source: &str,
        index: Option<usize>,
        replaced: &[usize],
        copied: &[EffectCopy],
        target: &str,
    ) -> Result<String, EditError> {
        let slide = at(source, "<Slide");
        let on = PastedOn::Key(target.into());
        let patches = paste_effects("deck.tsx", source, &slide, index, replaced, copied, &on)?;
        Ok(apply(source, &patches))
    }

    #[test]
    fn effects_are_copied_for_another_shape_with_every_prop_they_write() {
        let copied = copies(SLIDE, 1..3);
        // After the slide's effects, in their order.
        assert_eq!(
            copied_onto(SLIDE, &copied, "three"),
            SLIDE.replace(
                "    </Animate>",
                "      <FlyIn target=\"three\" from=\"left\" start=\"withPrevious\" />\n      <Wipe target=\"three\" duration={2} start=\"afterPrevious\" />\n    </Animate>"
            )
        );
        // Into a slide of another module without effects: its `Animate` and the names it needs.
        assert_eq!(
            copied_onto(PLAIN, &copied, "one"),
            "import { Animate, FlyIn, Wipe } from \"@typeslides/components\";\nexport default (\n  <Slide key=\"a\">\n    <Shape key=\"one\" />\n    <Animate>\n      <FlyIn target=\"one\" from=\"left\" start=\"withPrevious\" />\n      <Wipe target=\"one\" duration={2} start=\"afterPrevious\" />\n    </Animate>\n  </Slide>\n);\n"
        );
        assert_eq!(copied_onto(PLAIN, &[], "one"), PLAIN);
    }

    #[test]
    fn a_copied_effect_plays_in_the_slides_own_order() {
        let copied = copies(SLIDE, 0..1);
        for (source, target) in [(SLIDE, "three"), (PLAIN, "one")] {
            let out = copied_onto(source, &copied, target);
            let copy = format!("<Fade target=\"{target}\" repeat={{2}} />");
            assert!(out.contains(&copy), "{out}");
        }
    }

    #[test]
    fn copied_effects_take_the_place_of_those_the_shape_had() {
        let copied = copies(SLIDE, 1..2);
        let taken = |out: &str| {
            let animate = animate_source("deck.tsx", out, &at(out, "<Slide")).unwrap();
            let effects = animate.unwrap().effects;
            let read = |e: &EffectSource| (e.component.clone(), e.target.clone().unwrap());
            effects.iter().map(read).collect::<Vec<_>>()
        };
        let named = |all: &[(&str, &str)]| -> Vec<(String, String)> {
            let owned = |(c, t): &(&str, &str)| ((*c).to_owned(), (*t).to_owned());
            all.iter().map(owned).collect()
        };
        let out = in_place_of(SLIDE, &[0, 2], &copied, "one");
        assert_eq!(taken(&out), named(&[("FlyIn", "two"), ("FlyIn", "one")]));
        // Every effect of the slide replaced.
        let out = in_place_of(SLIDE, &[0, 1, 2], &copied, "one");
        assert_eq!(taken(&out), named(&[("FlyIn", "one")]));
        // Among the others, before one of those replaced.
        let out = placed(SLIDE, Some(1), &[0, 2], &copied, "one").unwrap();
        assert_eq!(taken(&out), named(&[("FlyIn", "one"), ("FlyIn", "two")]));
        assert!(placed(SLIDE, None, &[3], &copied, "one").is_err());
        assert!(placed(SLIDE, Some(4), &[], &copied, "one").is_err());
        assert!(placed(PLAIN, None, &[0], &copied, "one").is_err());
    }

    #[test]
    fn an_effect_the_source_computes_or_keeps_as_imported_has_no_copy() {
        let has = |effect: &str| {
            let source = format!("<Slide>\n  <Animate>\n    {effect}\n  </Animate>\n</Slide>\n");
            let animate = animate_source("deck.tsx", &source, &at(&source, "<Slide")).unwrap();
            let effect = &animate.unwrap().effects[0];
            assert!(effect.copied().is_none() || effect.copied_for_another().is_some());
            effect.copied_for_another().is_some()
        };
        assert!(has(
            "<Fade target=\"a\" duration={2} start=\"withPrevious\" />"
        ));
        assert!(has("<Fade duration={2} target={key} />"));
        assert!(has("<Fade target=\"a\" delay={-1}></Fade>"));
        assert!(!has("<Fade target=\"a\" duration={slow} />"));
        assert!(has("<Fade target=\"a\" trigger={key} />"));
        assert!(!has("<Fade target=\"a\" {...slow} />"));
        assert!(!has("<Kept effect={{ cTn: { presetId: 8 } }} />"));
    }

    #[test]
    fn an_effect_copied_for_another_shape_is_written_for_one() {
        let slide = at(SLIDE, "<Slide");
        let copied = copies(SLIDE, 1..2);
        let own = PastedOn::Own;
        assert!(paste_effects("deck.tsx", SLIDE, &slide, None, &[], &copied, &own).is_err());
        // A key that quotes cannot hold is written so that it reads back.
        let out = copied_onto(SLIDE, &copied, "a \"b\"");
        let animate = animate_source("deck.tsx", &out, &at(&out, "<Slide")).unwrap();
        let effects = animate.unwrap().effects;
        assert_eq!(effects[3].target.as_deref(), Some("a \"b\""));
    }

    #[test]
    fn effects_copied_for_a_keyless_shape_write_its_key_in_the_same_patch() {
        let src = "export default (\n  <Slide>\n    <Shape name=\"Total\" />\n    <Shape key=\"b\" />\n    <Animate>\n      <Zoom target=\"b\" delay={1} />\n    </Animate>\n  </Slide>\n);\n";
        let edit = EffectEdit::Paste {
            index: None,
            replaced: Vec::new(),
            effects: copies(src, 0..1),
            on: PastedOn::Written(at(src, "<Shape")),
        };
        let patches = edit_effects("deck.tsx", src, &at(src, "<Slide"), &edit).unwrap();
        assert_eq!(patches.len(), 1);
        let out = apply(src, &patches);
        let key = animate_source("deck.tsx", &out, &at(&out, "<Slide"))
            .unwrap()
            .unwrap()
            .effects[1]
            .target
            .clone()
            .unwrap();
        assert!(out.contains(&format!("<Shape key=\"{key}\"")), "{out}");
        assert!(
            out.contains(&format!("<Zoom target=\"{key}\" delay={{1}} />")),
            "{out}"
        );
    }
}
