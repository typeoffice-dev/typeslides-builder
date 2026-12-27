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

const PLAYED: &str = "<Slide>\n  <Animate>\n    <Fade target=\"a\" repeat={2} autoReverse speed=\"50%\" />\n    <Zoom target=\"b\" trigger=\"a\" repeat=\"untilNextClick\" rewind={false} accel={slow} />\n  </Animate>\n</Slide>\n";

#[test]
fn every_prop_an_effect_writes_is_read_with_its_literal() {
    let a = animate_source("deck.tsx", PLAYED, &slide(PLAYED))
        .unwrap()
        .unwrap();
    let written = |i: usize| -> Vec<(&str, Option<&EffectValue>)> {
        a.effects[i]
            .props
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_ref()))
            .collect()
    };
    let text = |s: &str| EffectValue::Text(s.to_string());
    assert_eq!(
        written(0),
        [
            // An attribute without a value is true.
            ("autoReverse", Some(&EffectValue::Flag(true))),
            ("repeat", Some(&EffectValue::Number(2.0))),
            ("speed", Some(&text("50%"))),
            ("target", Some(&text("a"))),
        ]
    );
    assert_eq!(
        written(1),
        [
            // A computed value is no literal.
            ("accel", None),
            ("repeat", Some(&text("untilNextClick"))),
            ("rewind", Some(&EffectValue::Flag(false))),
            ("target", Some(&text("b"))),
            ("trigger", Some(&text("a"))),
        ]
    );
    assert_eq!(a.effects[0].trigger(), None);
    assert_eq!(a.effects[1].trigger(), Some(&text("a")));
}

#[test]
fn a_flag_and_a_trigger_are_written_on_the_effect() {
    let at = slide(PLAYED);
    let set = |i, name, v: Option<EffectValue>| {
        run(
            PLAYED,
            set_effect_prop("deck.tsx", PLAYED, &at, i, name, v.as_ref()).unwrap(),
        )
    };
    assert_eq!(
        set(0, "rewind", Some(EffectValue::Flag(true))),
        PLAYED.replace("speed=\"50%\" />", "speed=\"50%\" rewind={true} />")
    );
    assert_eq!(
        set(0, "autoReverse", Some(EffectValue::Flag(false))),
        PLAYED.replace(" autoReverse ", " autoReverse={false} ")
    );
    assert_eq!(
        set(1, "trigger", None),
        PLAYED.replace(" trigger=\"a\"", "")
    );
    assert!(set_effect_prop("deck.tsx", PLAYED, &at, 1, "accel", None).is_err());
}

/// The first effect a trigger starts no longer waits for the one before it; the others keep how
/// they start.
#[test]
fn the_first_effect_a_trigger_starts_starts_by_itself() {
    let src = "<Slide>\n  <Animate>\n    <Fade target=\"a\" />\n    <Wipe target=\"b\" start=\"withPrevious\" />\n    <Zoom target=\"c\" start=\"withPrevious\" />\n  </Animate>\n</Slide>\n";
    let edit = EffectEdit::Trigger {
        indices: vec![1, 2],
        by: WrittenTrigger::Value(EffectValue::Text("d".into())),
    };
    let edited = run(
        src,
        edit_effects("deck.tsx", src, &slide(src), &edit).unwrap(),
    );
    assert_eq!(
        edited,
        src.replace("\"b\" start=\"withPrevious\"", "\"b\" trigger=\"d\"")
            .replace(
                "\"c\" start=\"withPrevious\"",
                "\"c\" start=\"withPrevious\" trigger=\"d\""
            )
    );
}

const KEPT_SLIDE: &str = "<Slide>\n  <Animate>\n    <Fade target=\"a\" />\n    <Kept effect={{ cTn: { presetClass: \"emph\", presetId: 8 } }} start=\"withPrevious\" />\n  </Animate>\n</Slide>\n";

#[test]
fn a_kept_effect_is_read_among_the_effects_and_changes_only_its_order_start_and_trigger() {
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
    let triggered = run(
        KEPT_SLIDE,
        set_effect_prop(
            "deck.tsx",
            KEPT_SLIDE,
            &at,
            1,
            "trigger",
            Some(&EffectValue::Text("b".into())),
        )
        .unwrap(),
    );
    assert!(
        triggered.contains("start=\"withPrevious\" trigger=\"b\" />"),
        "{triggered}"
    );
    for name in ["duration", "delay", "from", "repeat", "speed"] {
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
    let computed =
        "<Slide>\n  <Animate>\n    <Fade target=\"a\" duration={d} />\n  </Animate>\n</Slide>\n";
    assert!(set_effect_prop("deck.tsx", computed, &slide(computed), 0, "duration", None).is_err());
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
        add_effect_for_shape("deck.tsx", keyed, &slide(keyed), &at, None, "Fade", None).unwrap(),
    );
    assert!(
        out.contains("<Fade target=\"x\" />") && !out.contains("x-2"),
        "{out}"
    );
}

/// Effects written with comments between them, on lines of their own and inside others'.
const FOUR: &str = "<Slide>\n  <Animate>\n    <Fade target=\"a\" />\n    {/* the reasons */}\n    <Wipe\n      target=\"b\"\n      from=\"left\"\n    />\n    <Zoom target=\"c\" delay={1} />\n    <Appear target=\"d\" />\n  </Animate>\n</Slide>\n";

fn changed(source: &str, change: &EffectChange) -> Result<String, EditError> {
    change_effects("deck.tsx", source, &slide(source), change).map(|patches| run(source, patches))
}

#[test]
fn effects_change_their_props_and_their_order_in_one_patch() {
    let change = EffectChange {
        order: vec![0, 2, 1, 3],
        sets: vec![
            (1, "delay".into(), Some(EffectValue::Number(0.5))),
            (2, "delay".into(), None),
            (
                3,
                "start".into(),
                Some(EffectValue::Text("withPrevious".into())),
            ),
        ],
        kinds: Vec::new(),
    };
    let text = changed(FOUR, &change).unwrap();
    let after = animate_source("deck.tsx", &text, &slide(&text))
        .unwrap()
        .unwrap();
    let read: Vec<_> = after
        .effects
        .iter()
        .map(|e| (e.component.as_str(), e.delay, e.start.as_deref()))
        .collect();
    assert_eq!(
        read,
        [
            ("Fade", Some(0.0), Some("onClick")),
            ("Zoom", Some(0.0), Some("onClick")),
            ("Wipe", Some(0.5), Some("onClick")),
            ("Appear", Some(0.0), Some("withPrevious")),
        ]
    );
    // What stands between the effects stays, and an effect of several lines keeps its shape.
    assert!(text.contains("{/* the reasons */}"), "{text}");
    assert!(
        text.contains("    <Wipe\n      target=\"b\"\n      from=\"left\" delay={0.5}\n    />\n"),
        "{text}"
    );
    assert_eq!(change.place_after(1), 2);
    assert_eq!(change.place_after(3), 3);
}

#[test]
fn only_the_effects_that_leave_their_run_are_written_elsewhere() {
    // The first goes last: the three after it keep every byte of theirs.
    let change = EffectChange {
        order: vec![1, 2, 3, 0],
        ..EffectChange::default()
    };
    let text = changed(FOUR, &change).unwrap();
    let kept = &FOUR[FOUR.find("    {/*").unwrap()..FOUR.find("  </Animate>").unwrap()];
    assert_eq!(
        text,
        format!("<Slide>\n  <Animate>\n{kept}    <Fade target=\"a\" />\n  </Animate>\n</Slide>\n")
    );
    assert_eq!(changed(FOUR, &EffectChange::default()).unwrap(), FOUR);
}

#[test]
fn a_change_that_names_an_effect_twice_or_one_that_is_not_there_is_refused() {
    let ordered = |order: Vec<usize>| EffectChange {
        order,
        ..EffectChange::default()
    };
    assert!(changed(FOUR, &ordered(vec![0, 1, 2])).is_err());
    assert!(changed(FOUR, &ordered(vec![0, 1, 1, 3])).is_err());
    assert!(changed(FOUR, &ordered(vec![0, 1, 2, 4])).is_err());
    let outside = EffectChange {
        sets: vec![(4, "delay".into(), None)],
        ..EffectChange::default()
    };
    assert!(changed(FOUR, &outside).is_err());
}

#[test]
fn an_effect_takes_another_component_with_its_props_in_one_patch() {
    let change = EffectChange {
        sets: vec![
            (1, "from".into(), None),
            (1, "duration".into(), Some(EffectValue::Number(0.5))),
        ],
        kinds: vec![(1, "Split".into())],
        ..EffectChange::default()
    };
    let text = changed(FOUR, &change).unwrap();
    let after = animate_source("deck.tsx", &text, &slide(&text))
        .unwrap()
        .unwrap();
    assert_eq!(after.effects[1].component, "Split");
    assert_eq!(after.effects[1].target.as_deref(), Some("b"));
    assert_eq!(after.effects[1].from, None);
    assert_eq!(after.effects[1].duration, Some(0.5));
    let import = text.lines().next().unwrap();
    assert!(
        import.starts_with("import") && import.contains("Split"),
        "{text}"
    );
    // One written with a closing tag is renamed in both.
    let closed = FOUR.replace("<Fade target=\"a\" />", "<Fade target=\"a\"></Fade>");
    let change = EffectChange {
        kinds: vec![(0, "Wipe".into())],
        ..EffectChange::default()
    };
    let text = changed(&closed, &change).unwrap();
    assert!(text.contains("<Wipe target=\"a\"></Wipe>"), "{text}");
    let unknown = EffectChange {
        kinds: vec![(0, "Shape".into())],
        ..EffectChange::default()
    };
    assert!(changed(FOUR, &unknown).is_err());
}

#[test]
fn copied_effects_are_written_again_in_their_order() {
    let effects = animate_source("deck.tsx", SLIDE, &slide(SLIDE))
        .unwrap()
        .unwrap()
        .effects;
    let copies: Vec<EffectCopy> = effects[1..]
        .iter()
        .filter_map(EffectSource::copied)
        .collect();
    assert_eq!(copies.len(), 2);
    let out = run(
        SLIDE,
        paste_effects(
            "deck.tsx",
            SLIDE,
            &slide(SLIDE),
            Some(1),
            &[],
            &copies,
            &PastedOn::Own,
        )
        .unwrap(),
    );
    let after = animate_source("deck.tsx", &out, &slide(&out))
        .unwrap()
        .unwrap();
    let names: Vec<_> = after.effects.iter().map(|e| e.component.as_str()).collect();
    assert_eq!(names, ["Fade", "FlyIn", "Wipe", "FlyIn", "Wipe"]);
    assert_eq!(after.effects[1].props, effects[1].props);
    // A slide without effects takes its `Animate` with them.
    let out = run(
        PLAIN,
        paste_effects(
            "deck.tsx",
            PLAIN,
            &slide(PLAIN),
            None,
            &[],
            &copies,
            &PastedOn::Key("one".into()),
        )
        .unwrap(),
    );
    let after = animate_source("deck.tsx", &out, &slide(&out))
        .unwrap()
        .unwrap();
    let targets: Vec<_> = after.effects.iter().map(|e| e.target.as_deref()).collect();
    assert_eq!(targets, [Some("one"), Some("one")]);
    // What the source computes cannot be written again.
    let computed = animate_source("deck.tsx", PLAYED, &slide(PLAYED))
        .unwrap()
        .unwrap();
    assert!(computed.effects[1].copied().is_none());
}

/// `SLIDE` with `attributes` of its fly-in written on the effects at `places`.
fn given(attributes: Attributes, places: &[usize]) -> Result<Vec<EffectSource>, Unfit> {
    let read = |text: &str| {
        let animate = animate_source("deck.tsx", text, &slide(text));
        animate.unwrap().unwrap().effects
    };
    let effects = read(SLIDE);
    let copy = effects[1].copied().unwrap();
    let on = places.iter().map(|place| (*place, &effects[*place]));
    let change = copy.attributes_on(on, attributes)?;
    Ok(read(&changed(SLIDE, &change).unwrap()))
}

#[test]
fn the_attributes_of_an_effect_are_written_on_others() {
    let effect = Attributes {
        effect: true,
        ..Attributes::default()
    };
    let after = given(effect, &[0, 2]).unwrap();
    let names: Vec<_> = after.iter().map(|e| e.component.as_str()).collect();
    assert_eq!(names, ["FlyIn", "FlyIn", "FlyIn"]);
    assert_eq!(after[2].from.as_deref(), Some("left"));
    // Whose, when and how long stay the effect's own.
    assert_eq!(after[2].target.as_deref(), Some("one"));
    assert_eq!(after[2].start.as_deref(), Some("afterPrevious"));
    assert_eq!(after[2].duration, Some(2.0));

    let timing = Attributes {
        start: true,
        length: true,
        ..Attributes::default()
    };
    let after = given(timing, &[2]).unwrap();
    assert_eq!(after[2].component, "Wipe");
    assert_eq!(after[2].from, None);
    assert_eq!(after[2].start.as_deref(), Some("withPrevious"));
    // A fly-in and a wipe last the same unwritten.
    assert_eq!(after[2].duration, None);
    assert!(given(Attributes::default(), &[0]).is_ok());
}

#[test]
fn a_click_on_a_keyless_shape_starts_effects_with_its_key_in_the_same_patch() {
    let src = "export default (\n<Slide>\n  <Shape name=\"Total\" />\n  <Shape key=\"a\" />\n  <Animate>\n    <Fade target=\"a\" start=\"afterPrevious\" />\n    <Wipe target=\"a\" />\n    <Fade target=\"a\" />\n  </Animate>\n</Slide>\n);\n";
    let edited = |source: &str, starts: &str, bookmark: Option<&str>| {
        let (line, column) = position(source, source.find(starts).unwrap());
        let shape = Source {
            file: "deck.tsx".into(),
            line,
            column,
            end_line: line,
            end_column: column,
        };
        let bookmark = bookmark.map(str::to_string);
        let edit = EffectEdit::Trigger {
            indices: vec![0, 1],
            by: WrittenTrigger::ByShape { shape, bookmark },
        };
        let patches = edit_effects("deck.tsx", source, &slide(source), &edit).unwrap();
        assert_eq!(patches.len(), 1);
        run(source, patches)
    };
    let keyless = edited(src, "<Shape name", None);
    assert_eq!(
        keyless,
        src.replace("<Shape name", "<Shape key=\"total\" name")
            .replace(" start=\"afterPrevious\" />", " trigger=\"total\" />")
            .replace(
                "<Wipe target=\"a\" />",
                "<Wipe target=\"a\" trigger=\"total\" />"
            )
    );
    // The element that has a key is named by it, and another click takes the first one's place.
    assert_eq!(
        edited(&keyless, "<Shape key=\"a\"", None),
        keyless.replace("trigger=\"total\"", "trigger=\"a\"")
    );
    // A bookmark names the element that plays the media and the bookmark.
    let marked = edited(src, "<Shape name", Some("HERE"));
    let trigger = "trigger={{ bookmark: \"HERE\", media: \"total\" }}";
    assert_eq!(
        marked,
        keyless.replace("trigger=\"total\"", trigger),
        "{marked}"
    );
}
