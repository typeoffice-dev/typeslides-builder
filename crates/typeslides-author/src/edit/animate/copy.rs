//! Effects of one shape written again for another: what of an effect's source a copy takes, and
//! the edits that write the copies after a slide's effects.

use typecore_author::edit::{EditError, Patch};
use typecore_author::{ElementRanges, Value};
use typecore_registry::Source;

use super::{KEPT, for_shape, write_effects};

/// An effect as another shape takes it: its component and its props as written, but `target` and
/// `trigger`. A copy plays in the slide's own order, as PowerPoint 16.114 writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectCopy {
    component: String,
    /// Each prop with a space before it.
    props: String,
}

impl EffectCopy {
    /// An effect of `component` with `props`, each with a space before it.
    pub(super) fn new(component: &str, props: String) -> Self {
        EffectCopy {
            component: component.to_string(),
            props,
        }
    }

    /// What writes `effect` of `source` again.
    pub(super) fn of(source: &str, effect: &ElementRanges) -> Option<Self> {
        if effect.name == KEPT {
            return None;
        }
        let tag = effect
            .children
            .as_ref()
            .map_or(effect.range.end, |children| children.start);
        let mut copy = EffectCopy::new(&effect.name, String::new());
        let mut between = effect.name_range.end;
        for attribute in &effect.attributes {
            // A spread is no attribute: what stands between the attributes shows it.
            if !source
                .get(between..attribute.range.start)?
                .trim()
                .is_empty()
            {
                return None;
            }
            between = attribute.range.end;
            if matches!(attribute.name.as_str(), "target" | "trigger") {
                continue;
            }
            if !attribute
                .value
                .as_ref()
                .is_none_or(|v| written_out(source, v))
            {
                return None;
            }
            copy.props.push(' ');
            copy.props.push_str(source.get(attribute.range.clone())?);
        }
        let end = source.get(between..tag)?.trim();
        matches!(end, "/>" | ">").then_some(copy)
    }

    /// The effect component.
    pub(super) fn component(&self) -> &str {
        &self.component
    }

    /// Its element for the shape keyed `target`.
    pub(super) fn tsx(&self, target: &str) -> String {
        let EffectCopy { component, props } = self;
        format!("<{component} target=\"{target}\"{props} />")
    }
}

/// Whether `value` is written out where it stands: literals, and the lists and objects of them.
fn written_out(source: &str, value: &Value) -> bool {
    match value {
        Value::Literal(_) => true,
        // A spread among the entries is none of them, so the text shows it.
        Value::Object { range, entries } => {
            entries.iter().all(|(_, v)| written_out(source, v))
                && !source[range.clone()].contains("...")
        }
        Value::Array { range, items } => {
            items.iter().all(|v| written_out(source, v)) && !source[range.clone()].contains("...")
        }
        Value::Element(_) | Value::Computed(_) => false,
    }
}

/// Writes `copies`, effects of another shape, for the shape keyed `target` after the slide's
/// effects, in their order, in place of the effects `replaced`.
pub fn copy_effects(
    path: &str,
    source: &str,
    slide: &Source,
    replaced: &[usize],
    copies: &[EffectCopy],
    target: &str,
) -> Result<Vec<Patch>, EditError> {
    write_effects(path, source, slide, None, replaced, copies, target)
}

/// [`copy_effects`] for the element of the slide's own source that starts at `shape`, which is
/// given a `key` first when it has none, as
/// [`add_effect_for_shape`](super::add_effect_for_shape) does.
pub fn copy_effects_for_shape(
    path: &str,
    source: &str,
    slide: &Source,
    shape: &Source,
    replaced: &[usize],
    copies: &[EffectCopy],
) -> Result<Vec<Patch>, EditError> {
    for_shape(path, source, slide, shape, |keyed, key| {
        copy_effects(path, keyed, slide, replaced, copies, key)
    })
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use typecore_author::position;

    use super::super::{EffectEdit, EffectSource, animate_source, apply, edit_effects};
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
            .map(|effect| effect.copy.clone().unwrap())
            .collect()
    }

    /// `source` with `copied` written for the shape keyed `target`.
    fn copied_onto(source: &str, copied: &[EffectCopy], target: &str) -> String {
        in_place_of(source, &[], copied, target)
    }

    /// `source` with `copied` written for the shape keyed `target` in place of `replaced`.
    fn in_place_of(
        source: &str,
        replaced: &[usize],
        copied: &[EffectCopy],
        target: &str,
    ) -> String {
        let slide = at(source, "<Slide");
        let patches = copy_effects("deck.tsx", source, &slide, replaced, copied, target);
        apply(source, &patches.unwrap())
    }

    #[test]
    fn effects_are_copied_for_another_shape_with_every_prop_they_write() {
        let copied = copies(SLIDE, 1..3);
        // After the slide's effects, in their order.
        assert_eq!(
            copied_onto(SLIDE, &copied, "three"),
            SLIDE.replace(
                "    </Animate>",
                "      <FlyIn target=\"three\" start=\"withPrevious\" from=\"left\" />\n      <Wipe target=\"three\" start=\"afterPrevious\" duration={2} />\n    </Animate>"
            )
        );
        // Into a slide of another module without effects: its `Animate` and the names it needs.
        assert_eq!(
            copied_onto(PLAIN, &copied, "one"),
            "import { Animate, FlyIn, Wipe } from \"@typeslides/components\";\nexport default (\n  <Slide key=\"a\">\n    <Shape key=\"one\" />\n    <Animate>\n      <FlyIn target=\"one\" start=\"withPrevious\" from=\"left\" />\n      <Wipe target=\"one\" start=\"afterPrevious\" duration={2} />\n    </Animate>\n  </Slide>\n);\n"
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
        let slide = at(SLIDE, "<Slide");
        assert!(copy_effects("deck.tsx", SLIDE, &slide, &[3], &copied, "one").is_err());
    }

    #[test]
    fn an_effect_the_source_computes_or_keeps_as_imported_has_no_copy() {
        let has = |effect: &str| {
            let source = format!("<Slide>\n  <Animate>\n    {effect}\n  </Animate>\n</Slide>\n");
            let animate = animate_source("deck.tsx", &source, &at(&source, "<Slide")).unwrap();
            animate.unwrap().effects[0].copy.is_some()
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
    fn effects_copied_for_a_keyless_shape_write_its_key_in_the_same_patch() {
        let src = "export default (\n  <Slide>\n    <Shape name=\"Total\" />\n    <Shape key=\"b\" />\n    <Animate>\n      <Zoom target=\"b\" delay={1} />\n    </Animate>\n  </Slide>\n);\n";
        let edit = EffectEdit::CopyForShape {
            copies: copies(src, 0..1),
            replaced: Vec::new(),
            shape: at(src, "<Shape"),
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
