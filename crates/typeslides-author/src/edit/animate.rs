//! A slide's effects edited where they are written: the effect components inside the
//! slide's `Animate` element. An effect is taken out, moved among the others, given another
//! start, delay, duration or side, or added for a shape; the slide's timing follows because
//! `Animate` writes it from the effects in the order they stand.
//!
//! Every operation answers the one [`Patch`] that turns the source into its edited form,
//! covering only the text that differs, so what is written around the effects is kept. An
//! effect that stands first and starts with or after the previous one starts with the slide.

use typecore_author::edit::{
    EditError, Patch, ensure_element_key, fail, import_name, insert_child, move_element,
    whole_lines,
};
use typecore_author::position;
use typecore_author::{ChildPart, ElementRanges, Literal, Value, element_at, offset};
use typecore_registry::{KeyRules, Source};
use typeslides_registry::effect_presets;

use crate::{RUNTIME_SOURCE, is_component_source, presentation};

/// The value of an effect's prop an edit writes.
#[derive(Debug, Clone, PartialEq)]
pub enum EffectValue {
    /// A string, written as an attribute in quotes.
    Text(String),
    /// A number, written in braces.
    Number(f64),
}

/// An effect as written in the slide's source.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectSource {
    pub range: std::ops::Range<usize>,
    /// The effect component (`FlyIn`).
    pub component: String,
    /// The shape key it targets, when written as a literal.
    pub target: Option<String>,
    /// How it starts, `onClick` when `start` is not written; none when `start` is computed.
    pub start: Option<String>,
    /// The delay in seconds, 0 when not written; none when computed.
    pub delay: Option<f64>,
    /// The duration in seconds when written as a literal.
    pub duration: Option<f64>,
    /// The side written as `from`, when a literal.
    pub from: Option<String>,
}

/// The child of `Animate` that holds an imported effect no effect component writes: its
/// order and start may change, nothing else of it.
pub const KEPT: &str = "Kept";

/// The `Animate` element of a slide and its effects in the order written.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimateSource {
    pub range: std::ops::Range<usize>,
    pub effects: Vec<EffectSource>,
}

fn element(path: &str, source: &str, offset: usize) -> Result<ElementRanges, EditError> {
    let (line, column) = position(source, offset);
    let at = Source {
        file: path.to_string(),
        line,
        column,
        end_line: line,
        end_column: column,
    };
    match element_at(path, source, &at) {
        Ok(Some(e)) => Ok(e),
        Ok(None) => fail(format!("{path}: no element starts at byte {offset}")),
        Err(d) => fail(
            d.first()
                .map_or_else(|| format!("{path} does not parse"), ToString::to_string),
        ),
    }
}

fn slide_element(path: &str, source: &str, slide: &Source) -> Result<ElementRanges, EditError> {
    match element_at(path, source, slide) {
        Ok(Some(e)) => Ok(e),
        Ok(None) => fail(format!("{slide}: no slide element starts here")),
        Err(d) => fail(
            d.first()
                .map_or_else(|| format!("{path} does not parse"), ToString::to_string),
        ),
    }
}

fn number_of(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Literal(l) => match &l.value {
            Literal::Number(n) => Some(*n),
            _ => None,
        },
        _ => None,
    }
}

fn string_of(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Literal(l) => match &l.value {
            Literal::String(s) => Some(s.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The `Animate` element written directly in the slide element starting at `slide`, with its
/// effects. None when the slide writes none there. A child that is not an effect element
/// (computed, text) is refused: the effects are not all written where they can be edited.
pub fn animate_source(
    path: &str,
    source: &str,
    slide: &Source,
) -> Result<Option<AnimateSource>, EditError> {
    let slide = slide_element(path, source, slide)?;
    let animate = slide.parts.iter().find_map(|p| match p {
        ChildPart::Element(r) if source[r.clone()].starts_with("<Animate") => Some(r.start),
        _ => None,
    });
    let Some(start) = animate else {
        return Ok(None);
    };
    let animate = element(path, source, start)?;
    let mut effects = Vec::new();
    for part in &animate.parts {
        match part {
            ChildPart::Text(t) if matches!(&t.value, Literal::String(s) if s.trim().is_empty()) => {
            }
            ChildPart::Element(r) => {
                let e = element(path, source, r.start)?;
                if e.name != KEPT && !effect_presets().any(|p| p.name == e.name) {
                    return fail(format!("{path}: Animate holds {}, not an effect", e.name));
                }
                let start = match e.attribute("start") {
                    None => Some("onClick".to_string()),
                    Some(a) => string_of(a.value.as_ref()),
                };
                effects.push(EffectSource {
                    range: e.range.clone(),
                    component: e.name.clone(),
                    target: string_of(e.value_at(&["target"])),
                    start,
                    delay: match e.attribute("delay") {
                        None => Some(0.0),
                        Some(a) => number_of(a.value.as_ref()),
                    },
                    duration: number_of(e.value_at(&["duration"])),
                    from: string_of(e.value_at(&["from"])),
                });
            }
            _ => {
                return fail(format!(
                    "{path}: Animate holds a child that is not an effect"
                ));
            }
        }
    }
    Ok(Some(AnimateSource {
        range: animate.range,
        effects,
    }))
}

/// The patch from `old` to `new`: the text between their common prefix and suffix.
fn diff(file: &str, old: &str, new: &str) -> Vec<Patch> {
    if old == new {
        return Vec::new();
    }
    let prefix = old
        .bytes()
        .zip(new.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let prefix = (0..=prefix)
        .rev()
        .find(|i| old.is_char_boundary(*i) && new.is_char_boundary(*i))
        .unwrap_or(0);
    let max_suffix = old.len().min(new.len()) - prefix;
    let suffix = old
        .bytes()
        .rev()
        .zip(new.bytes().rev())
        .take(max_suffix)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = (0..=suffix)
        .rev()
        .find(|s| old.is_char_boundary(old.len() - s) && new.is_char_boundary(new.len() - s))
        .unwrap_or(0);
    vec![Patch::new(
        file,
        prefix..old.len() - suffix,
        &new[prefix..new.len() - suffix],
    )]
}

fn apply(source: &str, patches: &[Patch]) -> String {
    let mut sorted: Vec<&Patch> = patches.iter().collect();
    sorted.sort_by_key(|p| (p.range.start, p.range.end));
    let mut out = source.to_string();
    for p in sorted.into_iter().rev() {
        out.replace_range(p.range.clone(), &p.text);
    }
    out
}

/// The attribute text for `name` and `value`.
fn attribute(name: &str, value: &EffectValue) -> String {
    match value {
        EffectValue::Text(s) => format!("{name}=\"{s}\""),
        EffectValue::Number(n) => format!("{name}={{{n}}}"),
    }
}

fn effect_at<'a>(
    path: &str,
    animate: &'a AnimateSource,
    index: usize,
) -> Result<&'a EffectSource, EditError> {
    animate.effects.get(index).map_or_else(
        || {
            fail(format!(
                "{path}: Animate has {} effects, so there is no effect {index}",
                animate.effects.len()
            ))
        },
        Ok,
    )
}

fn required(path: &str, source: &str, slide: &Source) -> Result<AnimateSource, EditError> {
    animate_source(path, source, slide)?
        .map_or_else(|| fail(format!("{path}: the slide writes no Animate")), Ok)
}

/// Takes effect `index` out of the slide's `Animate`; the last effect takes the whole
/// `Animate` with it.
pub fn remove_effect(
    path: &str,
    source: &str,
    slide: &Source,
    index: usize,
) -> Result<Vec<Patch>, EditError> {
    let animate = required(path, source, slide)?;
    let effect = effect_at(path, &animate, index)?;
    let range = if animate.effects.len() == 1 {
        whole_lines(source, &animate.range)
    } else {
        whole_lines(source, &effect.range)
    };
    let removed = apply(source, &[Patch::new(path, range, "")]);
    Ok(diff(path, source, &removed))
}

/// Moves effect `index` to `to`, counted among the effects once it is taken out.
pub fn move_effect(
    path: &str,
    source: &str,
    slide: &Source,
    index: usize,
    to: usize,
) -> Result<Vec<Patch>, EditError> {
    let animate = required(path, source, slide)?;
    let effect = effect_at(path, &animate, index)?;
    if to >= animate.effects.len() {
        return fail(format!(
            "{path}: Animate has {} effects, so no effect moves to {to}",
            animate.effects.len()
        ));
    }
    let patches = move_element(
        path,
        source,
        effect.range.start,
        path,
        source,
        animate.range.start,
        Some(to),
    )?;
    let moved = apply(source, &patches);
    Ok(diff(path, source, &moved))
}

/// Writes prop `name` of effect `index` as `value`, or takes it out for none. A prop the
/// source computes is refused: its value is not written on the effect.
pub fn set_effect_prop(
    path: &str,
    source: &str,
    slide: &Source,
    index: usize,
    name: &str,
    value: Option<&EffectValue>,
) -> Result<Vec<Patch>, EditError> {
    let animate = required(path, source, slide)?;
    let effect = effect_at(path, &animate, index)?;
    // A kept effect's time node is written as imported: only its start changes.
    if effect.component == KEPT && name != "start" {
        return fail(format!(
            "{path}: effect {index} is kept as imported; only its order and start change"
        ));
    }
    let e = element(path, source, effect.range.start)?;
    let patch = match (e.attribute(name), value) {
        (Some(a), _) if matches!(&a.value, Some(Value::Computed(_))) => {
            return fail(format!(
                "{path}: `{name}` is computed, not written on the effect"
            ));
        }
        (Some(a), Some(v)) => Patch::new(path, a.range.clone(), attribute(name, v)),
        (Some(a), None) => {
            let before = source[..a.range.start].trim_end_matches([' ', '\t', '\r', '\n']);
            Patch::new(path, before.len()..a.range.end, "")
        }
        (None, Some(v)) => {
            let at = e
                .attributes
                .last()
                .map_or(e.name_range.end, |a| a.range.end);
            Patch::insert(path, at, format!(" {}", attribute(name, v)))
        }
        (None, None) => return Ok(Vec::new()),
    };
    let edited = apply(source, &[patch]);
    Ok(diff(path, source, &edited))
}

/// Adds effect component `component` for the shape keyed `target` at `index` of the slide's
/// `Animate` (last for none), writing `Animate` as the slide's last child when it has none.
/// `from` is written only for an effect that takes a side.
pub fn add_effect(
    path: &str,
    source: &str,
    slide: &Source,
    index: Option<usize>,
    component: &str,
    target: &str,
    from: Option<&str>,
) -> Result<Vec<Patch>, EditError> {
    let Some(preset) = effect_presets().find(|p| p.name == component) else {
        return fail(format!("{component} is not an effect component"));
    };
    if target.contains(['"', '\n']) {
        return fail(format!("{target} cannot be written as a shape key"));
    }
    let mut tsx = format!("<{component} target=\"{target}\"");
    if let (true, Some(side)) = (preset.directional, from) {
        tsx.push_str(&format!(" from=\"{side}\""));
    }
    tsx.push_str(" />");
    let existing = animate_source(path, source, slide)?;
    let existing_animate = existing.is_some();
    let patch = match existing {
        Some(animate) => {
            if index.is_some_and(|i| i > animate.effects.len()) {
                return fail(format!("{path}: no place {index:?} among the effects"));
            }
            insert_child(path, source, animate.range.start, index, &tsx)?
        }
        None => {
            let slide_el = slide_element(path, source, slide)?;
            insert_child(
                path,
                source,
                slide_el.range.start,
                None,
                &format!("<Animate>\n  {tsx}\n</Animate>"),
            )?
        }
    };
    let mut added = apply(source, &[patch]);
    let names: &[&str] = match existing_animate {
        true => &[],
        false => &["Animate"],
    };
    for name in names.iter().copied().chain([component]) {
        if let Some(p) = import_name(path, &added, name, RUNTIME_SOURCE, &is_component_source)? {
            added = apply(&added, &[p]);
        }
    }
    Ok(diff(path, source, &added))
}

/// [`add_effect`] for the element of the slide's own source that starts at `shape`, which is
/// given a `key` first when it has none, so the effect's `target` names it. The key and the
/// effect are one patch of the source. The element must stand in the slide element's source,
/// after its start, so the slide's position holds.
pub fn add_effect_for_shape(
    path: &str,
    source: &str,
    slide: &Source,
    shape: &Source,
    index: Option<usize>,
    component: &str,
    from: Option<&str>,
) -> Result<Vec<Patch>, EditError> {
    if shape.file != path || slide.file != path {
        return fail(format!(
            "{path}: the shape and the slide are not both written here"
        ));
    }
    let slide_at = offset(source, slide.line, slide.column);
    let shape_at = offset(source, shape.line, shape.column);
    if !matches!((slide_at, shape_at), (Some(s), Some(e)) if e > s) {
        return fail(format!(
            "{shape}: the shape is not written inside the slide element"
        ));
    }
    let keyed = ensure_element_key(path, source, shape, &KeyRules::default(), presentation())?;
    let mut keyed_source = source.to_string();
    if let Some(p) = &keyed.patch {
        keyed_source = apply(source, std::slice::from_ref(p));
    }
    let patches = add_effect(
        path,
        &keyed_source,
        slide,
        index,
        component,
        &keyed.key,
        from,
    )?;
    let edited = apply(&keyed_source, &patches);
    Ok(diff(path, source, &edited))
}

/// One change to a slide's effects, as the animation pane asks for it.
#[derive(Debug, Clone, PartialEq)]
pub enum EffectEdit {
    /// Takes effect `index` out.
    Remove { index: usize },
    /// Moves effect `index` to `to`, counted among the effects once it is taken out.
    Move { index: usize, to: usize },
    /// Writes prop `name` of effect `index`, or takes it out for none.
    Set {
        index: usize,
        name: String,
        value: Option<EffectValue>,
    },
    /// Adds `component` for the shape keyed `target` at `index` (last for none).
    Add {
        index: Option<usize>,
        component: String,
        target: String,
        from: Option<String>,
    },
    /// Adds `component` for the element written at `shape`, giving it a key first when it
    /// has none, as one change.
    AddForShape {
        index: Option<usize>,
        component: String,
        shape: Source,
        from: Option<String>,
    },
}

/// The patches that make `edit` of the slide element starting at `slide`.
pub fn edit_effects(
    path: &str,
    source: &str,
    slide: &Source,
    edit: &EffectEdit,
) -> Result<Vec<Patch>, EditError> {
    match edit {
        EffectEdit::Remove { index } => remove_effect(path, source, slide, *index),
        EffectEdit::Move { index, to } => move_effect(path, source, slide, *index, *to),
        EffectEdit::Set { index, name, value } => {
            set_effect_prop(path, source, slide, *index, name, value.as_ref())
        }
        EffectEdit::Add {
            index,
            component,
            target,
            from,
        } => add_effect(
            path,
            source,
            slide,
            *index,
            component,
            target,
            from.as_deref(),
        ),
        EffectEdit::AddForShape {
            index,
            component,
            shape,
            from,
        } => add_effect_for_shape(
            path,
            source,
            slide,
            shape,
            *index,
            component,
            from.as_deref(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_author::position;

    const SLIDE: &str = "export default (\n  <Slide key=\"a\">\n    <Shape key=\"one\" />\n    <Shape key=\"two\" />\n    <Animate>\n      <Fade target=\"one\" />\n      <FlyIn target=\"two\" start=\"withPrevious\" from=\"left\" />\n      <Wipe target=\"one\" start=\"afterPrevious\" duration={2} />\n    </Animate>\n  </Slide>\n);\n";
    const PLAIN: &str =
        "export default (\n  <Slide key=\"a\">\n    <Shape key=\"one\" />\n  </Slide>\n);\n";

    fn slide(source: &str) -> Source {
        let offset = source.find("<Slide").unwrap();
        let (line, column) = position(source, offset);
        Source {
            file: "deck.tsx".into(),
            line,
            column,
            end_line: line,
            end_column: column,
        }
    }

    fn run(source: &str, patches: Vec<Patch>) -> String {
        apply(source, &patches)
    }

    #[test]
    fn the_effects_are_read_in_order() {
        let a = animate_source("deck.tsx", SLIDE, &slide(SLIDE))
            .unwrap()
            .unwrap();
        let names: Vec<_> = a.effects.iter().map(|e| e.component.as_str()).collect();
        assert_eq!(names, ["Fade", "FlyIn", "Wipe"]);
        assert_eq!(a.effects[1].start.as_deref(), Some("withPrevious"));
        assert_eq!(a.effects[1].target.as_deref(), Some("two"));
        assert_eq!(a.effects[1].from.as_deref(), Some("left"));
        assert_eq!(a.effects[2].duration, Some(2.0));
        assert_eq!(a.effects[2].delay, Some(0.0));
        assert!(
            animate_source("deck.tsx", PLAIN, &slide(PLAIN))
                .unwrap()
                .is_none()
        );
    }

    const KEPT_SLIDE: &str = "<Slide>\n  <Animate>\n    <Fade target=\"a\" />\n    <Kept effect={{ cTn: { presetClass: \"emph\", presetId: 8 } }} start=\"withPrevious\" />\n  </Animate>\n</Slide>\n";

    #[test]
    fn a_kept_effect_is_read_among_the_effects_and_changes_only_its_order_and_start() {
        let at = slide(KEPT_SLIDE);
        let a = animate_source("deck.tsx", KEPT_SLIDE, &at)
            .unwrap()
            .unwrap();
        let names: Vec<_> = a.effects.iter().map(|e| e.component.as_str()).collect();
        assert_eq!(names, ["Fade", KEPT]);
        assert_eq!(a.effects[1].start.as_deref(), Some("withPrevious"));
        let started = run(
            KEPT_SLIDE,
            set_effect_prop(
                "deck.tsx",
                KEPT_SLIDE,
                &at,
                1,
                "start",
                Some(&EffectValue::Text("afterPrevious".into())),
            )
            .unwrap(),
        );
        assert!(started.contains("start=\"afterPrevious\" />"), "{started}");
        for name in ["duration", "delay", "from"] {
            assert!(
                set_effect_prop(
                    "deck.tsx",
                    KEPT_SLIDE,
                    &at,
                    1,
                    name,
                    Some(&EffectValue::Number(1.0))
                )
                .is_err(),
                "{name}"
            );
        }
        let moved = run(
            KEPT_SLIDE,
            move_effect("deck.tsx", KEPT_SLIDE, &at, 1, 0).unwrap(),
        );
        assert!(
            moved.find("<Kept").unwrap() < moved.find("<Fade").unwrap(),
            "{moved}"
        );
    }

    #[test]
    fn removing_the_middle_effect_leaves_the_rest_as_written() {
        let out = run(
            SLIDE,
            remove_effect("deck.tsx", SLIDE, &slide(SLIDE), 1).unwrap(),
        );
        assert_eq!(
            out,
            SLIDE.replace(
                "      <FlyIn target=\"two\" start=\"withPrevious\" from=\"left\" />\n",
                ""
            )
        );
    }

    #[test]
    fn removing_the_first_effect_leaves_the_next_effects_start_as_written() {
        let src = "<Slide>\n  <Animate>\n    <Fade target=\"a\" />\n    <Wipe target=\"b\" start=\"afterPrevious\" duration={2} />\n  </Animate>\n</Slide>\n";
        let out = run(src, remove_effect("deck.tsx", src, &slide(src), 0).unwrap());
        assert_eq!(
            out,
            "<Slide>\n  <Animate>\n    <Wipe target=\"b\" start=\"afterPrevious\" duration={2} />\n  </Animate>\n</Slide>\n"
        );
    }

    #[test]
    fn removing_the_last_effect_removes_animate() {
        let src = "<Slide>\n  <Shape key=\"a\" />\n  <Animate>\n    <Fade target=\"a\" />\n  </Animate>\n</Slide>\n";
        let out = run(src, remove_effect("deck.tsx", src, &slide(src), 0).unwrap());
        assert_eq!(out, "<Slide>\n  <Shape key=\"a\" />\n</Slide>\n");
    }

    #[test]
    fn an_effect_moves_later_and_earlier() {
        let src = "<Slide>\n  <Animate>\n    <Fade target=\"a\" />\n    <Zoom target=\"b\" start=\"withPrevious\" />\n    <Split target=\"c\" />\n  </Animate>\n</Slide>\n";
        let later = run(
            src,
            move_effect("deck.tsx", src, &slide(src), 1, 2).unwrap(),
        );
        assert_eq!(
            later,
            "<Slide>\n  <Animate>\n    <Fade target=\"a\" />\n    <Split target=\"c\" />\n    <Zoom target=\"b\" start=\"withPrevious\" />\n  </Animate>\n</Slide>\n"
        );
        let earlier = run(
            src,
            move_effect("deck.tsx", src, &slide(src), 2, 0).unwrap(),
        );
        assert_eq!(
            earlier,
            "<Slide>\n  <Animate>\n    <Split target=\"c\" />\n    <Fade target=\"a\" />\n    <Zoom target=\"b\" start=\"withPrevious\" />\n  </Animate>\n</Slide>\n"
        );
        assert!(
            move_effect("deck.tsx", src, &slide(src), 1, 1)
                .unwrap()
                .is_empty()
        );
        // The effect moved ahead of a click effect keeps its own start; being first, it starts
        // with the slide.
        let first = run(
            src,
            move_effect("deck.tsx", src, &slide(src), 1, 0).unwrap(),
        );
        assert_eq!(
            first,
            "<Slide>\n  <Animate>\n    <Zoom target=\"b\" start=\"withPrevious\" />\n    <Fade target=\"a\" />\n    <Split target=\"c\" />\n  </Animate>\n</Slide>\n"
        );
    }

    #[test]
    fn props_are_set_replaced_and_taken_out() {
        let s = slide(SLIDE);
        let set = |i, name, v: Option<EffectValue>| {
            run(
                SLIDE,
                set_effect_prop("deck.tsx", SLIDE, &s, i, name, v.as_ref()).unwrap(),
            )
        };
        assert_eq!(
            set(1, "start", Some(EffectValue::Text("afterPrevious".into()))),
            SLIDE.replace("start=\"withPrevious\"", "start=\"afterPrevious\"")
        );
        // The first effect may start with the slide.
        assert_eq!(
            set(0, "start", Some(EffectValue::Text("afterPrevious".into()))),
            SLIDE.replacen(
                "<Fade target=\"one\" />",
                "<Fade target=\"one\" start=\"afterPrevious\" />",
                1
            )
        );
        assert_eq!(
            set(2, "duration", Some(EffectValue::Number(0.5))),
            SLIDE.replace("duration={2}", "duration={0.5}")
        );
        assert_eq!(
            set(1, "from", Some(EffectValue::Text("top".into()))),
            SLIDE.replace("from=\"left\"", "from=\"top\"")
        );
        assert_eq!(set(2, "duration", None), SLIDE.replace(" duration={2}", ""));
        assert!(set_effect_prop("deck.tsx", SLIDE, &s, 5, "start", None).is_err());
        let computed = "<Slide>\n  <Animate>\n    <Fade target=\"a\" duration={d} />\n  </Animate>\n</Slide>\n";
        assert!(
            set_effect_prop("deck.tsx", computed, &slide(computed), 0, "duration", None).is_err()
        );
    }

    #[test]
    fn an_effect_is_added_in_a_new_or_existing_animate() {
        let s = slide(SLIDE);
        let out = run(
            SLIDE,
            add_effect("deck.tsx", SLIDE, &s, Some(1), "Wipe", "two", Some("top")).unwrap(),
        );
        assert!(
            out.contains(
                "<Fade target=\"one\" />\n      <Wipe target=\"two\" from=\"top\" />\n      <FlyIn"
            ),
            "{out}"
        );
        let out = run(
            SLIDE,
            add_effect("deck.tsx", SLIDE, &s, None, "Zoom", "two", Some("top")).unwrap(),
        );
        assert!(
            out.contains("<Zoom target=\"two\" />\n    </Animate>"),
            "{out}"
        );
        let p = slide(PLAIN);
        let out = run(
            PLAIN,
            add_effect("deck.tsx", PLAIN, &p, None, "Fade", "one", None).unwrap(),
        );
        assert_eq!(
            out,
            "import { Animate, Fade } from \"@typeslides/components\";\nexport default (\n  <Slide key=\"a\">\n    <Shape key=\"one\" />\n    <Animate>\n      <Fade target=\"one\" />\n    </Animate>\n  </Slide>\n);\n"
        );
        assert!(add_effect("deck.tsx", PLAIN, &p, None, "Box", "one", None).is_err());
        // An added first effect leaves the old first effect after it, which starts as written.
        let src = "<Slide>\n  <Animate>\n    <Fade target=\"a\" start=\"onClick\" />\n  </Animate>\n</Slide>\n";
        let out = run(
            src,
            add_effect("deck.tsx", src, &slide(src), Some(0), "Zoom", "b", None).unwrap(),
        );
        assert!(
            out.contains("<Slide>\n  <Animate>\n    <Zoom target=\"b\" />\n    <Fade"),
            "{out}"
        );
    }

    #[test]
    fn an_effect_for_a_keyless_shape_writes_its_key_in_the_same_patch() {
        let src = "export default (\n  <Slide>\n    <Shape name=\"Total\" />\n  </Slide>\n);\n";
        let shape = {
            let o = src.find("<Shape").unwrap();
            let (line, column) = position(src, o);
            Source {
                file: "deck.tsx".into(),
                line,
                column,
                end_line: line,
                end_column: column,
            }
        };
        let patches =
            add_effect_for_shape("deck.tsx", src, &slide(src), &shape, None, "Fade", None).unwrap();
        assert_eq!(patches.len(), 1);
        let out = run(src, patches);
        assert!(
            out.contains("<Shape key=\"total\" name=\"Total\" />"),
            "{out}"
        );
        assert!(out.contains("<Fade target=\"total\" />"), "{out}");
        assert!(out.starts_with("import { Animate, Fade }"), "{out}");
        // A shape that has a key is used as it is.
        let keyed = "export default (\n  <Slide>\n    <Shape key=\"x\" />\n  </Slide>\n);\n";
        let o = keyed.find("<Shape").unwrap();
        let (line, column) = position(keyed, o);
        let at = Source {
            file: "deck.tsx".into(),
            line,
            column,
            end_line: line,
            end_column: column,
        };
        let out = run(
            keyed,
            add_effect_for_shape("deck.tsx", keyed, &slide(keyed), &at, None, "Fade", None)
                .unwrap(),
        );
        assert!(
            out.contains("<Fade target=\"x\" />") && !out.contains("x-2"),
            "{out}"
        );
    }
}
