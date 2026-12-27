use super::*;

#[test]
fn an_effect_a_bookmark_of_a_shape_taken_out_starts_plays_in_the_slides_own_order() {
    let zoom = |media: &str| {
        let bookmark = [("media", text(media)), ("bookmark", text("chorus"))];
        let bookmark = bookmark.map(|(name, value)| (name.to_string(), value));
        let mut effect = Node::new("Zoom");
        effect.props.insert(TARGET.into(), text("box"));
        let trigger = Prop::Object(bookmark.into_iter().collect());
        effect.props.insert(TRIGGER.into(), trigger);
        effect
    };
    let mut animate = Node::new(ANIMATE);
    animate.children.push(zoom("song").into());
    animate.children.push(zoom("film").into());
    let mut slide = Node::new("Slide");
    slide.children.push(animate.into());
    let taken = without_shapes(&slide, &BTreeSet::from(["song"]), &|_| false).unwrap();
    let [NameTaken::Prop(effect, TRIGGER)] = &taken[..] else {
        panic!("{taken:?}");
    };
    assert_eq!(effect.props, zoom("song").props);
}
/// An `Animate` of effects, each its target and what starts it.
fn animate(effects: &[(&str, Option<&str>)]) -> Node {
    let mut animate = Node::new(ANIMATE);
    for (target, trigger) in effects {
        let mut effect = Node::new("Fade");
        effect.props.insert(TARGET.into(), text(target));
        if let Some(trigger) = trigger {
            effect.props.insert(TRIGGER.into(), text(trigger));
        }
        animate.children.push(effect.into());
    }
    let mut slide = Node::new("Slide");
    slide.children.push(animate.into());
    slide
}

fn target(effect: &Node) -> &str {
    match effect.props.get(TARGET) {
        Some(Prop::String(key)) => key,
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_a_click_started_goes_after_the_slides_own_effects() {
    let slide = animate(&[
        ("a", Some("button")),
        ("b", None),
        ("c", Some("other")),
        ("d", Some("button")),
        ("e", None),
        ("f", Some("other")),
    ]);
    let [NameTaken::Moved(moved)] = &taken_of(&slide, "button")[..] else {
        panic!("{:?}", taken_of(&slide, "button"));
    };
    let targets: Vec<&str> = moved.effects.iter().map(|e| target(e)).collect();
    assert_eq!((targets, target(moved.after)), (vec!["a", "d"], "e"));
    assert_eq!((moved.prop, &*moved.parent.component), (TRIGGER, ANIMATE));
    // Of two shapes that leave, one's effects stand before the other's.
    let gone = BTreeSet::from(["button", "other"]);
    let taken = without_shapes(&slide, &gone, &|_| false).unwrap();
    let [NameTaken::Moved(moved)] = &taken[..] else {
        panic!("{taken:?}");
    };
    let targets: Vec<&str> = moved.effects.iter().map(|e| target(e)).collect();
    assert_eq!(targets, ["a", "d", "c", "f"]);
}

#[test]
fn what_a_click_started_stays_where_it_is_written_behind_the_slides_own_effects() {
    let slide = animate(&[
        ("a", None),
        ("b", Some("button")),
        ("c", Some("other")),
        ("d", Some("button")),
    ]);
    let taken = taken_of(&slide, "button");
    let [NameTaken::Prop(b, TRIGGER), NameTaken::Prop(d, TRIGGER)] = &taken[..] else {
        panic!("{taken:?}");
    };
    assert_eq!((target(b), target(d)), ("b", "d"));
}

#[test]
fn two_sequences_written_among_each_other_come_one_after_another() {
    let slide = animate(&[
        ("a", Some("button")),
        ("b", Some("other")),
        ("c", Some("button")),
    ]);
    let gone = BTreeSet::from(["button", "other"]);
    let taken = without_shapes(&slide, &gone, &|_| false).unwrap();
    let [NameTaken::Prop(a, TRIGGER), NameTaken::Moved(moved)] = &taken[..] else {
        panic!("{taken:?}");
    };
    let targets: Vec<&str> = moved.effects.iter().map(|e| target(e)).collect();
    assert_eq!((target(a), target(moved.after)), ("a", "a"));
    assert_eq!(targets, ["c", "b"]);
}

fn text(value: &str) -> Prop {
    Prop::String(value.to_string())
}

fn object<const N: usize>(entries: [(&str, Prop); N]) -> Prop {
    Prop::Object(
        entries
            .map(|(name, value)| (name.to_string(), value))
            .into(),
    )
}

/// The timing that plays the video `film` and appears each of `shapes`.
fn timing(shapes: &[&str]) -> Prop {
    let on = |shape: &str| object([("spTgt", object([("spid", text(shape))]))]);
    let video = object([(
        "cMediaNode",
        object([
            ("cTn", object([("fill", text("hold"))])),
            ("tgtEl", on("film")),
        ]),
    )]);
    let effects = shapes.iter().map(|shape| {
        let behaviour = object([
            ("cTn", object([("dur", Prop::Number(1.0))])),
            ("tgtEl", on(shape)),
        ]);
        object([("set", object([("cBhvr", behaviour)]))])
    });
    let nodes: Vec<Prop> = [object([("video", video)])]
        .into_iter()
        .chain(effects)
        .collect();
    let root = object([
        ("nodeType", text("tmRoot")),
        ("childTnLst", object([("choice", Prop::List(nodes))])),
    ]);
    object([("tnLst", object([("par", object([("cTn", root)]))]))])
}

fn taken_of<'n>(slide: &'n Node, gone: &str) -> Vec<NameTaken<'n>> {
    without_shapes(slide, &BTreeSet::from([gone]), &|_| false).unwrap()
}

#[test]
fn a_timing_kept_as_imported_names_the_shapes_left_by_their_keys() {
    let mut slide = Node::new("Slide");
    slide.props.insert(TIMING.into(), timing(&["box"]));
    assert_eq!(taken_of(&slide, "other"), []);
    let [NameTaken::Value(_, TIMING, left)] = &taken_of(&slide, "film")[..] else {
        panic!("the video's node leaves and the effect stays");
    };
    let names = |key: &str| {
        let keys = BTreeSet::from([key]);
        plays_on(left, &keys)
    };
    assert!(names("box") && !names("film"), "{left:?}");
    slide.props.insert(TIMING.into(), timing(&[]));
    let taken = taken_of(&slide, "film");
    assert_eq!(taken, [NameTaken::Prop(&slide, TIMING)]);
}

#[test]
fn a_timing_in_alternate_content_leaves_as_an_element() {
    let registry = Registry::shared();
    let mut held = Node::new(registry.component_name(TIMING_TYPE));
    if let Prop::Object(props) = timing(&[]) {
        held.props = props;
    }
    let mut choice = Node::new("Choice");
    choice.children.push(held.clone().into());
    let mut slide = Node::new("Slide");
    slide.children.push(choice.into());
    assert_eq!(taken_of(&slide, "film"), [NameTaken::Element(&held)]);
}

#[test]
fn an_end_of_a_connector_kept_as_imported_lets_go_of_its_shape() {
    let end = |shape: &str| object([("id", text(shape)), ("idx", Prop::Number(1.0))]);
    let connected = |ends: Prop| object([("cNvCxnSpPr", ends)]);
    let mut wire = Node::new(CONNECTOR);
    let both = object([("stCxn", end("box")), ("endCxn", end("disc"))]);
    wire.props
        .insert(CONNECTOR_PROPERTIES.into(), connected(both));
    let mut slide = Node::new("Slide");
    slide.children.push(wire.clone().into());
    let left = connected(object([("endCxn", end("disc"))]));
    let expected = NameTaken::Value(&wire, CONNECTOR_PROPERTIES, left);
    assert_eq!(taken_of(&slide, "box"), [expected]);
}

#[test]
fn a_shape_that_leaves_is_known_by_the_number_it_states() {
    let mut button = Node::new("Shape");
    button.key = Some("button".into());
    let number = object([("cNvPr", object([("id", Prop::Number(3.0))]))]);
    button.props.insert("nvSpPr".into(), number);
    let mut wire = Node::new(CONNECTOR);
    let end = object([("id", Prop::Number(3.0)), ("idx", Prop::Number(1.0))]);
    let ends = object([("cNvCxnSpPr", object([("stCxn", end)]))]);
    wire.props.insert(CONNECTOR_PROPERTIES.into(), ends);
    let mut slide = Node::new("Slide");
    slide.children.push(button.into());
    slide.children.push(wire.clone().into());
    let leaves = |node: &Node| node.key.as_deref() == Some("button");
    let taken = without_shapes(&slide, &BTreeSet::from(["button"]), &leaves).unwrap();
    let left = object([("cNvCxnSpPr", object([]))]);
    let expected = NameTaken::Value(&wire, CONNECTOR_PROPERTIES, left);
    assert_eq!(taken, [expected]);
}

#[test]
fn one_event_written_alone_leaves_with_its_shape() {
    let record = object([("objId", text("box"))]);
    let records = object([(EVENT_RECORDS, object([("nullEvt", record)]))]);
    let mut slide = Node::new("Slide");
    slide
        .props
        .insert(EXTENSIONS.into(), object([(EXTENSION, records)]));
    let taken = taken_of(&slide, "box");
    assert_eq!(taken, [NameTaken::Prop(&slide, EXTENSIONS)]);
}

#[test]
fn the_events_recorded_of_a_shape_leave_with_it() {
    let event = |shape: &str| object([("kind", text("trigger")), ("target", text(shape))]);
    let mut narration = Node::new(NARRATION);
    let events = Prop::List(vec![event("box"), event("disc")]);
    narration.props.insert(EVENTS.into(), events);
    let click = |shape: &str| object([("triggerEvt", object([("objId", text(shape))]))]);
    let extensions = |records: Vec<Prop>| {
        let records = object([(EVENT_RECORDS, object([("choice", Prop::List(records))]))]);
        object([(EXTENSION, Prop::List(vec![records]))])
    };
    let mut slide = Node::new("Slide");
    let both = extensions(vec![click("box"), click("disc")]);
    slide.props.insert(EXTENSIONS.into(), both);
    slide.children.push(narration.clone().into());
    assert_eq!(
        taken_of(&slide, "box"),
        [
            NameTaken::Value(&slide, EXTENSIONS, extensions(vec![click("disc")])),
            NameTaken::Value(&narration, EVENTS, Prop::List(vec![event("disc")])),
        ]
    );
    slide
        .props
        .insert(EXTENSIONS.into(), extensions(vec![click("box")]));
    slide.children.clear();
    let taken = taken_of(&slide, "box");
    assert_eq!(taken, [NameTaken::Prop(&slide, EXTENSIONS)]);
}
