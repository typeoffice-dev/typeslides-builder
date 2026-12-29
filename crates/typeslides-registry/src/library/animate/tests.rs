//! What each prop of an effect writes, and that the reader gives the call back.

use std::collections::BTreeMap;

use crate::builds::{Shapes, add_build_list};
use crate::restructure::LIFTED_COMPONENTS;
use crate::sound::Sound;
use crate::{PRESENTATION_COMPONENTS, Registry};
use typecore_registry::diagnostic::{Code, Diagnostic};
use typecore_registry::node::{Child, Node, Prop, object};

mod emphases;
mod saved;
mod text_builds;

fn registry() -> Registry {
    Registry::new(&PRESENTATION_COMPONENTS)
}

fn n(v: f64) -> Prop {
    Prop::Number(v)
}

fn effect(component: &str, props: &[(&str, Prop)]) -> Node {
    let mut node = Node::new(component).prop("target", "box".into());
    for (name, value) in props {
        node.props.insert((*name).to_string(), value.clone());
    }
    node
}

fn animate(effects: Vec<Node>) -> Node {
    let mut call = Node::new("Animate");
    call.children = effects.into_iter().map(Child::from).collect();
    call
}

/// Three shapes without text.
fn shapes() -> Vec<Child> {
    let keys = ["box", "button", "other"].into_iter();
    keys.map(|key| {
        Child::from(
            Node::new("Shape")
                .keyed(key)
                .prop("geometry", "rect".into()),
        )
    })
    .collect()
}

/// A sound with the bookmarks `names`, a second apart.
fn sound_call(key: &str, names: &[&str]) -> Node {
    let frame = ["x", "y", "width", "height"].map(|side| (side, "1cm".into()));
    let marks = names.iter().enumerate();
    let marks = marks.map(|(i, name)| object([("name", (*name).into()), ("at", n(i as f64))]));
    Node::new("Sound")
        .keyed(key)
        .prop("src", "media/tone.mp3".into())
        .prop("frame", object(frame))
        .prop("bookmarks", Prop::List(marks.collect()))
}

/// The picture of such a sound.
fn sound(key: &str, names: &[&str]) -> Child {
    let call = sound_call(key, names);
    let sound = Sound::read(&call).unwrap_or_else(|(prop, why)| panic!("{prop} {why}"));
    let picture = sound.picture(&registry(), &call, key, None);
    Child::from(picture.expect("a picture"))
}

/// Three shapes without text and the sound `tone` with the bookmarks `Here` and `Later`.
fn shapes_and_a_sound() -> Vec<Child> {
    let mut out = shapes();
    out.push(sound("tone", &["Here", "Later"]));
    out
}

/// The XML a slide of three shapes without text writes with the call.
fn slide_xml(call: &Node) -> String {
    written(&shapes(), call, None).unwrap_or_else(|f| panic!("{f:?}"))
}

/// The XML a slide of `shapes` writes with the call, its text in `language` where it states none.
fn written(
    shapes: &[Child],
    call: &Node,
    language: Option<&str>,
) -> Result<String, Vec<Diagnostic>> {
    registry().slide_timing_xml(
        shapes,
        &Child::from(call.clone()),
        &BTreeMap::new(),
        language,
    )
}

/// PowerPoint builds what stands in a graphic frame as one, and the slide an imported timing is
/// compared with says so of a chart, a diagram and an embedded object, which are lifted out of it.
#[test]
fn an_effect_on_what_stands_in_a_graphic_frame_is_built_as_one() {
    let call = animate(vec![effect("Fade", &[])]);
    for component in LIFTED_COMPONENTS {
        let shapes = [Child::from(Node::new(*component).keyed("box"))];
        let xml = written(&shapes, &call, None).unwrap_or_else(|f| panic!("{component}: {f:?}"));
        let id = quoted(&xml, r#"<p:spTgt spid=""#)[0];
        let built = format!(r#"<p:bldGraphic spid="{id}" grpId="0"><p:bldAsOne/></p:bldGraphic>"#);
        assert!(xml.contains(&built), "{component}: {xml}");
    }
}

/// The slide's `p:timing`.
fn timing_xml(call: &Node) -> String {
    let xml = slide_xml(call);
    let at = xml.find("<p:timing").expect("a timing is written");
    xml[at..].to_string()
}

/// The text between each `before` in `xml` and the quote after it.
fn quoted<'x>(xml: &'x str, before: &str) -> Vec<&'x str> {
    xml.match_indices(before)
        .map(|(at, tag)| {
            let rest = &xml[at + tag.len()..];
            &rest[..rest.find('"').expect("a quote")]
        })
        .collect()
}

/// The `p:cTn` elements of effects, as their start tags.
fn effect_tags(xml: &str) -> Vec<&str> {
    xml.match_indices("<p:cTn ")
        .map(|(at, _)| &xml[at..at + xml[at..].find('>').expect("a tag ends") + 1])
        .filter(|tag| tag.contains("presetID"))
        .collect()
}

/// The delay each group of the timing's steps states.
fn group_delays(call: &Node) -> Vec<f64> {
    fn pars(ctn: &Prop) -> Vec<Prop> {
        let Prop::Object(o) = ctn else { return vec![] };
        let Some(Prop::Object(nodes)) = o.get("childTnLst") else {
            return vec![];
        };
        match nodes.get("par") {
            Some(Prop::List(items)) => items
                .iter()
                .filter_map(|p| match p {
                    Prop::Object(o) => o.get("cTn").cloned(),
                    _ => None,
                })
                .collect(),
            _ => vec![],
        }
    }
    let timing = registry().expand(call).unwrap_or_else(|f| panic!("{f}"));
    let step = |path: &[&str]| {
        path.iter()
            .fold(Prop::Object(timing.props.clone()), |v, k| match v {
                Prop::Object(mut o) => o.remove(*k).unwrap_or(Prop::Null),
                _ => Prop::Null,
            })
    };
    let main = step(&["tnLst", "par", "cTn", "childTnLst", "seq", "cTn"]);
    pars(&main)
        .iter()
        .flat_map(pars)
        .map(|group| {
            let Prop::Object(o) = &group else { panic!() };
            match o.get("stCondLst") {
                Some(Prop::Object(c)) => match c.get("cond") {
                    Some(Prop::Object(c)) => match c.get("delay") {
                        Some(Prop::Number(d)) => *d,
                        other => panic!("{other:?}"),
                    },
                    other => panic!("{other:?}"),
                },
                other => panic!("{other:?}"),
            }
        })
        .collect()
}

fn refused(props: &[(&str, Prop)]) -> String {
    match registry().expand(&animate(vec![effect("Fade", props)])) {
        Ok(_) => panic!("{props:?} is written"),
        Err(f) => f.to_string(),
    }
}

#[test]
fn an_effect_states_how_its_pass_plays_beside_its_preset() {
    let tag = |props: &[(&str, Prop)]| {
        let xml = timing_xml(&animate(vec![effect("Fade", props)]));
        let tags = effect_tags(&xml);
        assert_eq!(tags.len(), 1, "{xml}");
        tags[0].to_string()
    };
    assert_eq!(
        tag(&[]),
        r#"<p:cTn id="5" presetID="10" presetClass="entr" presetSubtype="0" fill="hold" nodeType="clickEffect">"#
    );
    for (props, stated) in [
        (vec![("repeat", n(3.0))], r#" repeatCount="3000" "#),
        (vec![("repeat", n(1.5))], r#" repeatCount="1500" "#),
        (
            vec![("repeat", "untilSlideEnd".into())],
            r#" repeatCount="indefinite" "#,
        ),
        (vec![("autoReverse", Prop::Bool(true))], r#" autoRev="1" "#),
        (vec![("rewind", Prop::Bool(true))], r#" fill="remove" "#),
        (vec![("accel", "30%".into())], r#" accel="30000" "#),
        (vec![("decel", "12.5%".into())], r#" decel="12500" "#),
        (vec![("speed", "200%".into())], r#" spd="200000" "#),
    ] {
        let tag = tag(&props);
        assert!(tag.contains(stated), "{props:?}: {tag}");
    }
}

#[test]
fn an_effect_repeats_until_the_click_that_starts_the_next_step() {
    let xml = timing_xml(&animate(vec![effect(
        "Fade",
        &[("repeat", "untilNextClick".into())],
    )]));
    assert!(
        xml.contains(concat!(
            r#"<p:endCondLst><p:cond evt="onNext" delay="0"><p:tgtEl><p:sldTgt/></p:tgtEl></p:cond>"#,
            "</p:endCondLst>"
        )),
        "{xml}"
    );
}

#[test]
fn a_value_an_effect_cannot_play_is_refused() {
    for (props, named) in [
        (vec![("repeat", n(0.0))], "repeat"),
        (vec![("repeat", "forever".into())], "repeat"),
        (vec![("accel", n(30.0))], "accel"),
        (vec![("accel", "120%".into())], "accel"),
        (
            vec![("accel", "60%".into()), ("decel", "50%".into())],
            "accel and decel",
        ),
        (vec![("speed", "0%".into())], "speed"),
        (vec![("rewind", "yes".into())], "rewind"),
        (vec![("trigger", n(4.0))], "trigger"),
    ] {
        let message = refused(&props);
        assert!(message.contains(named), "{props:?}: {message}");
    }
}

#[test]
fn a_group_starts_when_the_longest_play_of_the_one_before_it_ends() {
    let after = |props: &[(&str, Prop)]| {
        let delays = group_delays(&animate(vec![
            effect("Fade", props),
            effect("Fade", &[("start", "afterPrevious".into())]),
        ]));
        assert_eq!(delays.len(), 2);
        assert_eq!(delays[0], 0.0);
        delays[1]
    };
    assert_eq!(after(&[]), 500.0);
    assert_eq!(after(&[("delay", n(0.25))]), 750.0);
    assert_eq!(after(&[("repeat", n(3.0))]), 1500.0);
    assert_eq!(after(&[("autoReverse", Prop::Bool(true))]), 1000.0);
    assert_eq!(
        after(&[
            ("repeat", n(3.0)),
            ("autoReverse", Prop::Bool(true)),
            ("delay", n(0.25))
        ]),
        3250.0
    );
    // PowerPoint counts neither an effect's speed nor how it gathers it, and repeats without an
    // end as one.
    assert_eq!(after(&[("speed", "200%".into())]), 500.0);
    assert_eq!(after(&[("accel", "50%".into())]), 500.0);
    assert_eq!(after(&[("repeat", "untilSlideEnd".into())]), 500.0);
    assert_eq!(after(&[("repeat", "untilNextClick".into())]), 500.0);
    // A shorter member of the group moves nothing.
    let delays = group_delays(&animate(vec![
        effect("Fade", &[("duration", n(2.0))]),
        effect(
            "Wipe",
            &[("start", "withPrevious".into()), ("repeat", n(3.0))],
        ),
        effect("Zoom", &[("start", "afterPrevious".into())]),
    ]));
    assert_eq!(delays, [0.0, 2000.0]);
}

#[test]
fn the_effects_of_a_trigger_play_in_a_sequence_a_click_on_its_shape_starts() {
    let call = animate(vec![
        effect("Fade", &[]),
        effect("Zoom", &[("trigger", "button".into())]),
        effect("Wipe", &[("start", "afterPrevious".into())]),
        effect(
            "FadeOut",
            &[
                ("trigger", "button".into()),
                ("start", "afterPrevious".into()),
            ],
        ),
        effect("Split", &[("trigger", "button".into())]),
        effect("Appear", &[("trigger", "other".into())]),
    ]);
    let xml = timing_xml(&call);
    let sequences: Vec<&str> = xml.split("<p:seq ").skip(1).collect();
    assert_eq!(sequences.len(), 3, "{xml}");
    let presets = |xml| quoted(xml, "presetID=\"");
    assert_eq!(presets(sequences[0]), ["10", "22"]);
    assert_eq!(presets(sequences[1]), ["23", "10", "16"]);
    assert_eq!(presets(sequences[2]), ["1"]);
    // The tree's own number comes first, then the box's and the button's.
    let slide = slide_xml(&call);
    let button = quoted(&slide, "<p:cNvPr id=\"")[2];
    let click = format!(
        r#"<p:cond evt="onClick" delay="0"><p:tgtEl><p:spTgt spid="{button}"/></p:tgtEl></p:cond>"#
    );
    assert_eq!(sequences[1].matches(&click).count(), 2, "{}", sequences[1]);
    assert!(
        sequences[1].contains(
            r#"restart="whenNotActive" fill="hold" evtFilter="cancelBubble" nodeType="interactiveSeq""#
        ),
        "{}",
        sequences[1]
    );
    // The click on the shape plays the first step; the second waits for another click.
    assert_eq!(sequences[1].matches(r#"delay="indefinite""#).count(), 1);
    // The numbers run through the tree in document order.
    let ids: Vec<u32> = quoted(&xml, "<p:cTn id=\"")
        .iter()
        .map(|id| id.parse().expect("a number"))
        .collect();
    assert_eq!(ids, (1..=ids.len() as u32).collect::<Vec<_>>());
}

/// The trigger that is the bookmark `name` of the media `media`.
fn bookmark(media: &str, name: &str) -> Prop {
    object([("media", media.into()), ("bookmark", name.into())])
}

#[test]
fn the_effects_of_a_bookmark_play_in_a_sequence_the_bookmark_starts() {
    let call = animate(vec![
        effect("Zoom", &[("trigger", bookmark("tone", "Here"))]),
        effect("Fade", &[("trigger", "button".into())]),
        effect(
            "Wipe",
            &[
                ("trigger", bookmark("tone", "Here")),
                ("start", "withPrevious".into()),
            ],
        ),
    ]);
    let slide = written(&shapes_and_a_sound(), &call, None).unwrap_or_else(|f| panic!("{f:?}"));
    let xml = &slide[slide.find("<p:timing").expect("a timing is written")..];
    let sequences: Vec<&str> = xml.split("<p:seq ").skip(1).collect();
    assert_eq!(sequences.len(), 2, "{xml}");
    let presets = |xml| quoted(xml, "presetID=\"");
    assert_eq!(presets(sequences[0]), ["23", "22"]);
    assert_eq!(presets(sequences[1]), ["10"]);
    let tone = quoted(&slide, "<p:cNvPr id=\"")[4];
    let reached = format!(
        r#"<p:cond evt="onMediaBookmark" delay="0"><p:tgtEl><p14:bmkTgt spid="{tone}" bmkName="Here"/></p:tgtEl></p:cond>"#
    );
    assert_eq!(
        sequences[0].matches(&reached).count(),
        2,
        "{}",
        sequences[0]
    );
}

#[test]
fn a_bookmark_names_its_sound_beside_the_nodes_that_play_it() {
    let mut shapes = shapes();
    shapes.push(Child::from(sound_call("tone", &["Here"])));
    let call = animate(vec![effect(
        "Zoom",
        &[("trigger", bookmark("tone", "Here"))],
    )]);
    let slide = written(&shapes, &call, None).unwrap_or_else(|f| panic!("{f:?}"));
    let tone = quoted(&slide, "<p:cNvPr id=\"")[4];
    assert_eq!(slide.matches("<p:cMediaNode ").count(), 1, "{slide}");
    let named = quoted(&slide, "<p14:bmkTgt spid=\"");
    assert_eq!(named, [tone, tone], "{slide}");
}

/// PowerPoint repairs a slide whose timing names a bookmark its media does not have.
#[test]
fn an_effect_no_bookmark_of_the_slide_starts_is_told_and_left_out() {
    for (trigger, actual, expected) in [
        (bookmark("tone", "There"), "There", &["Here", "Later"][..]),
        (bookmark("music", "Here"), "music", &["tone"][..]),
        // A shape that plays nothing has no bookmarks.
        (bookmark("button", "Here"), "button", &["tone"][..]),
    ] {
        let call = animate(vec![
            effect("Zoom", &[("trigger", trigger)]),
            effect("Fade", &[("trigger", bookmark("tone", "Later"))]),
            effect("Wipe", &[]),
        ]);
        let shapes = shapes_and_a_sound();
        let told = written(&shapes, &call, None).expect_err("the slide lacks the bookmark");
        let [told] = &told[..] else {
            panic!("{told:?}");
        };
        assert_eq!(told.code, Code::ReferenceDangling, "{told:?}");
        assert_eq!(told.prop.as_deref(), Some("trigger"));
        assert_eq!(told.actual.as_deref(), Some(actual));
        assert_eq!(told.expected, expected);

        // The other effects play, and nothing of it is in the timing.
        let r = registry();
        let mut timing = r.expand(&call).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(
            add_build_list(&mut timing, &Shapes::of(&r, &shapes, None)).len(),
            1
        );
        let nodes = format!("{:?}", timing.props);
        assert!(
            nodes.contains("Later") && !nodes.contains("There"),
            "{nodes}"
        );
        let call = animate(vec![
            effect("Fade", &[("trigger", bookmark("tone", "Later"))]),
            effect("Wipe", &[]),
        ]);
        let mut without = r.expand(&call).unwrap_or_else(|f| panic!("{f}"));
        assert!(add_build_list(&mut without, &Shapes::of(&r, &shapes, None)).is_empty());
        assert_eq!(timing.props, without.props);
    }
}

#[test]
fn a_trigger_that_is_half_a_bookmark_is_refused() {
    for trigger in [
        object([("media", "button".into())]),
        object([("media", "button".into()), ("bookmark", "".into())]),
        object([
            ("media", "button".into()),
            ("bookmark", "Here".into()),
            ("at", n(1.0)),
        ]),
    ] {
        let message = refused(&[("trigger", trigger)]);
        assert!(message.contains("bookmark"), "{message}");
    }
}

/// As the import prints a timing: every field that may repeat as a list, and an angle or a
/// percent with its unit.
fn printed(value: &Prop, key: &str) -> Prop {
    match value {
        Prop::Object(o) => {
            let inner = Prop::Object(o.iter().map(|(k, v)| (k.clone(), printed(v, k))).collect());
            match key {
                "par" | "seq" | "cond" => Prop::List(vec![inner]),
                _ => inner,
            }
        }
        Prop::List(items) => Prop::List(items.iter().map(|i| printed(i, "")).collect()),
        Prop::Number(v) if ["accel", "decel", "spd"].contains(&key) => {
            Prop::String(format!("{}%", v / 1000.0))
        }
        Prop::Number(v) if ["by", "rAng"].contains(&key) => {
            Prop::String(format!("{}deg", v / 60_000.0))
        }
        other => other.clone(),
    }
}

fn read_back(call: &Node) -> Node {
    let r = registry();
    let timing = r.expand(call).unwrap_or_else(|f| panic!("{f}"));
    r.raise_timing(&printed(&Prop::Object(timing.props), ""), &[], None)
        .expect("the timing reads back")
}

#[test]
fn every_prop_reads_back_from_the_timing_it_writes() {
    for (component, props) in [
        ("Fade", vec![("repeat", n(3.0))]),
        ("Fade", vec![("repeat", n(0.5))]),
        ("Zoom", vec![("repeat", "untilNextClick".into())]),
        ("Zoom", vec![("repeat", "untilSlideEnd".into())]),
        ("Wipe", vec![("autoReverse", Prop::Bool(true))]),
        ("FadeOut", vec![("rewind", Prop::Bool(true))]),
        (
            "FlyIn",
            vec![
                ("from", "left".into()),
                ("accel", "30%".into()),
                ("decel", "12.5%".into()),
                ("speed", "150%".into()),
                ("duration", n(1.25)),
                ("delay", n(0.5)),
            ],
        ),
        (
            "Split",
            vec![
                ("trigger", "button".into()),
                ("repeat", n(2.0)),
                ("rewind", Prop::Bool(true)),
            ],
        ),
    ] {
        let call = animate(vec![effect(component, &props)]);
        assert_eq!(read_back(&call), call, "{component} {props:?}");
    }
    // Sequences read back one after the other: the slide's own, then each trigger's.
    let call = animate(vec![
        effect("Fade", &[]),
        effect("Wipe", &[("start", "afterPrevious".into())]),
        effect("Zoom", &[("trigger", "button".into())]),
        effect(
            "FadeOut",
            &[
                ("trigger", "button".into()),
                ("start", "withPrevious".into()),
            ],
        ),
        effect("Appear", &[("trigger", "other".into())]),
        effect("Fade", &[("trigger", bookmark("other", "Here"))]),
        effect("Zoom", &[("trigger", bookmark("other", "There"))]),
    ]);
    assert_eq!(read_back(&call), call);
}

/// PowerPoint names the kind of each click step and of each group in it in a presentation it opened
/// in the binary format, and in no other.
#[test]
fn the_steps_and_their_groups_state_their_kinds_where_the_call_says_so() {
    let mut call = animate(vec![
        effect("Fade", &[]),
        effect("Zoom", &[("start", "withPrevious".into())]),
        effect("Wipe", &[("start", "afterPrevious".into())]),
        effect("FadeOut", &[("trigger", "button".into())]),
        effect(
            "Appear",
            &[
                ("trigger", "button".into()),
                ("start", "afterPrevious".into()),
            ],
        ),
    ]);
    let unnamed = timing_xml(&call);
    assert_eq!(read_back(&call), call);
    call.props
        .insert("groupKinds".to_string(), Prop::Bool(true));
    let named = timing_xml(&call);
    let kinds = quoted(&named, "nodeType=\"");
    assert_eq!(
        kinds,
        [
            "tmRoot",
            "mainSeq",
            "clickPar",
            "withGroup",
            "clickEffect",
            "withEffect",
            "afterGroup",
            "afterEffect",
            "interactiveSeq",
            "clickPar",
            "withGroup",
            "clickEffect",
            "afterGroup",
            "afterEffect",
        ]
    );
    // The kinds are all that differs.
    let mut without = named.clone();
    for kind in ["clickPar", "withGroup", "afterGroup"] {
        without = without.replace(&format!(" nodeType=\"{kind}\""), "");
    }
    assert_eq!(without, unnamed);
    assert_eq!(read_back(&call), call);
    call.props
        .insert("groupKinds".to_string(), "clickPar".into());
    let why = registry().expand(&call).expect_err("no kind is named");
    assert!(
        why.to_string().contains("groupKinds is true or false"),
        "{why}"
    );
}

#[test]
fn an_effect_with_a_value_its_component_does_not_write_is_kept_beside_the_others() {
    let r = registry();
    let timing = r
        .expand(&animate(vec![
            effect("Fade", &[]),
            effect("Wipe", &[("start", "withPrevious".into())]),
        ]))
        .expect("expands");
    // The fade's filter gathers speed on its own node, which no prop of `Fade` states.
    fn ease(value: &mut Prop) -> bool {
        match value {
            Prop::Object(o) => {
                if o.get("filter") == Some(&Prop::String("fade".into()))
                    && let Some(Prop::Object(behaviour)) = o.get_mut("cBhvr")
                    && let Some(Prop::Object(ctn)) = behaviour.get_mut("cTn")
                {
                    ctn.insert("accel".into(), Prop::Number(50_000.0));
                    return true;
                }
                o.values_mut().any(ease)
            }
            Prop::List(items) => items.iter_mut().any(ease),
            _ => false,
        }
    }
    let mut eased = Prop::Object(timing.props);
    assert!(ease(&mut eased));
    let back = r.raise_timing(&eased, &[], None).expect("reads");
    let names: Vec<&str> = back
        .children
        .iter()
        .filter_map(|c| match c {
            Child::Node(n) => Some(n.component.as_str()),
            Child::Text(_) => None,
        })
        .collect();
    assert_eq!(names, ["Kept", "Wipe"]);
    // The call writes the slide the timing does.
    let mut shown = Node::new(r.component_name("p:CT_SlideTiming"));
    let Prop::Object(props) = eased else {
        unreachable!()
    };
    shown.props = props;
    let shapes = vec![Child::from(
        Node::new("Shape")
            .keyed("box")
            .prop("geometry", "rect".into()),
    )];
    let none = BTreeMap::new();
    // A `Kept` never carries a build group, so the comparison takes the shape's from neither.
    let written = |call: Child| {
        r.slide_timing_xml(&shapes, &call, &none, None)
            .map(|xml| xml.replace(" grpId=\"0\"", "").replace(" grpId=\"1\"", ""))
            .map(|xml| match xml.find("<p:bldLst>") {
                Some(at) => xml[..at].to_string(),
                None => xml[..xml.find("</p:timing>").expect("a timing")].to_string(),
            })
    };
    let from_call = written(Child::from(back));
    assert!(from_call.is_ok(), "{from_call:?}");
    assert_eq!(from_call, written(Child::from(shown)));
}

/// A kept effect's own repeats: PowerPoint starts the next group after one pass where only the
/// length of the repeats is stated, and after one where none is asked for.
#[test]
fn the_group_after_a_kept_effect_starts_where_powerpoint_counts_its_end() {
    let after = |stated: &[(&str, Prop)]| {
        let mut ctn = object([
            ("presetId", n(8.0)),
            ("presetClass", "emph".into()),
            (
                "childTnLst",
                object([(
                    "animRot",
                    object([
                        ("by", n(21_600_000.0)),
                        ("cBhvr", object([("cTn", object([("dur", n(2000.0))]))])),
                    ]),
                )]),
            ),
        ]);
        if let Prop::Object(props) = &mut ctn {
            props.extend(stated.iter().map(|(k, v)| ((*k).to_string(), v.clone())));
        }
        let node = Node::new("Kept").prop("effect", object([("cTn", ctn)]));
        let delays = group_delays(&animate(vec![
            node,
            effect("Fade", &[("start", "afterPrevious".into())]),
        ]));
        delays[1]
    };
    assert_eq!(after(&[]), 2000.0);
    assert_eq!(after(&[("repeatDur", n(5000.0))]), 2000.0);
    assert_eq!(after(&[("repeatCount", n(0.0))]), 2000.0);
    assert_eq!(after(&[("repeatCount", n(2000.0))]), 4000.0);
}

#[test]
fn a_kept_effect_plays_in_the_sequence_its_trigger_names() {
    let kept = |trigger: Option<&str>| {
        let node = object([(
            "cTn",
            object([
                ("presetId", n(8.0)),
                ("presetClass", "emph".into()),
                ("fill", "hold".into()),
                ("stCondLst", object([("cond", object([("delay", n(0.0))]))])),
                (
                    "childTnLst",
                    object([(
                        "animRot",
                        object([
                            ("by", n(21_600_000.0)),
                            (
                                "cBhvr",
                                object([
                                    ("cTn", object([("dur", n(2000.0)), ("fill", "hold".into())])),
                                    (
                                        "tgtEl",
                                        object([("spTgt", object([("spid", "box".into())]))]),
                                    ),
                                    (
                                        "attrNameLst",
                                        object([("attrName", Prop::List(vec!["r".into()]))]),
                                    ),
                                ]),
                            ),
                        ]),
                    )]),
                ),
            ]),
        )]);
        let mut kept = Node::new("Kept").prop("effect", node);
        if let Some(shape) = trigger {
            kept.props.insert("trigger".into(), shape.into());
        }
        kept
    };
    let xml = timing_xml(&animate(vec![kept(Some("button"))]));
    assert!(xml.contains(r#"nodeType="interactiveSeq""#), "{xml}");
    assert!(!xml.contains(r#"nodeType="mainSeq""#), "{xml}");
    // What follows it waits for its own length.
    let delays = group_delays(&animate(vec![
        kept(None),
        effect("Fade", &[("start", "afterPrevious".into())]),
    ]));
    assert_eq!(delays, [0.0, 2000.0]);
}
