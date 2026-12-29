//! The effects that play over a text part by part, against what PowerPoint 16.114 wrote for the
//! same builds of the same text (`testing/powerpoint-probes/effect-options`).

use super::*;
use crate::narration::NAMESPACES;

/// The text of the probe: seven words, thirty letters without spaces, the second paragraph one
/// level deeper.
const TEXT: [(f64, &str); 3] = [
    (0.0, "Alpha bravo charlie"),
    (1.0, "가나 다라"),
    (0.0, "Delta echo"),
];

/// A filled shape keyed `key` whose paragraphs are `paragraphs`, each its level and its text.
pub(super) fn filled(key: &str, paragraphs: &[(f64, &str)]) -> Child {
    shape(key, paragraphs, true)
}

fn shape(key: &str, paragraphs: &[(f64, &str)], filled: bool) -> Child {
    let mut node = Node::new("Shape")
        .keyed(key)
        .prop("geometry", "rect".into());
    if filled {
        node = node.prop("fill", "#DCE6F2".into());
    }
    for (level, text) in paragraphs {
        let mut paragraph = Node::new("P").prop("level", n(*level));
        if !text.is_empty() {
            paragraph = paragraph.child(*text);
        }
        node = node.child(paragraph);
    }
    Child::from(node)
}

/// The call read back from the timing a slide of `shapes` writes with `call`, as an import reads
/// it: from its XML, the shapes named by their keys and the values printed with their units.
pub(super) fn read_from(shapes: &[Child], call: &Node, language: Option<&str>) -> Node {
    let xml = written(shapes, call, language).unwrap_or_else(|f| panic!("{f:?}"));
    let mut timing = xml[xml.find("<p:timing").expect("a timing")..]
        .replace("</p:sld>", "")
        .replacen("<p:timing", &format!("<p:timing {NAMESPACES}"), 1);
    for (shape, id) in shapes.iter().zip(&quoted(&xml, "<p:cNvPr id=\"")[1..]) {
        let Child::Node(shape) = shape else { continue };
        let key = shape.key.as_deref().expect("a key");
        timing = timing.replace(&format!("spid=\"{id}\""), &format!("spid=\"{key}\""));
    }
    let (node, lost) = registry()
        .node_from_xml("p:CT_SlideTiming", &timing, &BTreeMap::new())
        .expect("the timing reads");
    assert!(lost.is_empty(), "{lost:?}");
    registry()
        .raise_timing(&printed(&Prop::Object(node.props), ""), shapes, language)
        .expect("the timing raises")
}

/// The delay of each group of the timing `xml` holds, in milliseconds.
fn groups(xml: &str) -> Vec<u32> {
    xml.match_indices("<p:cTn ")
        .filter_map(|(at, _)| {
            let tag = &xml[at..at + xml[at..].find('>')? + 1];
            let container = !tag.contains("presetID") && !tag.contains("dur=");
            let delay = xml[at + tag.len()..]
                .strip_prefix("<p:stCondLst><p:cond delay=\"")
                .and_then(|rest| rest.split('"').next()?.parse().ok());
            delay.filter(|_| container)
        })
        .collect()
}

/// Each effect of the timing in `xml` as the part of the shape it plays on, its start and its
/// delay.
fn parts(xml: &str) -> Vec<(String, String, u32)> {
    xml.match_indices("presetID=")
        .map(|(at, _)| {
            let effect = &xml[at..];
            let target = &effect[effect.find("<p:spTgt ").expect("a target")..];
            let target = &target[..target.find("</p:tgtEl>").expect("its end")];
            let part = match quoted(target, "<p:pRg st=\"").first() {
                Some(first) => format!("paragraph {first}"),
                None if target.contains("<p:bg/>") => "background".to_string(),
                None => "shape".to_string(),
            };
            let start = quoted(effect, "nodeType=\"")[0].to_string();
            let delay = quoted(effect, "<p:cond delay=\"")[0].parse();
            (part, start, delay.expect("a delay"))
        })
        .collect()
}

/// The part, the start and the delay [`parts`] answers.
fn played(part: &str, start: &str, delay: u32) -> (String, String, u32) {
    (part.to_string(), start.to_string(), delay)
}

/// The start tags of the build list's entries.
fn build_entries(xml: &str) -> Vec<&str> {
    xml.match_indices("<p:bldP ")
        .map(|(at, _)| &xml[at..at + xml[at..].find('>').expect("a tag ends") + 1])
        .collect()
}

fn fade(props: &[(&str, Prop)]) -> Node {
    effect("Fade", props)
}

fn next() -> Node {
    let mut next = effect("Fade", &[("start", "afterPrevious".into())]);
    next.props.insert("target".into(), "other".into());
    next
}

/// The slide of the probe with `first` and an effect after it.
fn followed(first: Node, language: Option<&str>) -> String {
    let shapes = [filled("box", &TEXT), filled("other", &[(0.0, "Next")])];
    written(&shapes, &animate(vec![first, next()]), language).unwrap_or_else(|f| panic!("{f:?}"))
}

#[test]
fn words_and_letters_take_turns_on_the_effects_own_time_node() {
    for (props, stated) in [
        (
            vec![("build", "word".into())],
            r#"<p:iterate type="wd"><p:tmPct val="10000"/></p:iterate>"#,
        ),
        (
            vec![("build", "letter".into()), ("gap", "2.5%".into())],
            r#"<p:iterate type="lt"><p:tmPct val="2500"/></p:iterate>"#,
        ),
        (
            vec![("build", "word".into()), ("gap", n(0.2))],
            r#"<p:iterate type="wd"><p:tmAbs val="200"/></p:iterate>"#,
        ),
        // A pass of no time has no share to stand apart by: half a second.
        (
            vec![("build", "letter".into()), ("duration", n(0.0))],
            r#"<p:iterate type="lt"><p:tmAbs val="500"/></p:iterate>"#,
        ),
    ] {
        let xml = followed(fade(&props), None);
        assert!(xml.contains(stated), "{props:?}: {xml}");
        assert_eq!(parts(&xml)[0], played("shape", "clickEffect", 0));
        assert!(build_entries(&xml)[0].ends_with(r#"grpId="0" animBg="1"/>"#));
    }
    let none = followed(fade(&[("build", "object".into())]), None);
    assert!(!none.contains("<p:iterate"), "{none}");
}

#[test]
fn the_group_after_words_or_letters_starts_when_the_last_of_them_ends() {
    let after = |props: &[(&str, Prop)]| groups(&followed(fade(props), None))[1];
    let word = || ("build", "word".into());
    assert_eq!(after(&[word()]), 800);
    assert_eq!(after(&[("build", "letter".into())]), 1950);
    assert_eq!(after(&[word(), ("duration", n(2.0))]), 3200);
    assert_eq!(after(&[word(), ("repeat", n(2.0))]), 1600);
    assert_eq!(after(&[word(), ("gap", n(0.5))]), 3500);
}

/// A word is what stands between white space, and in Japanese and Chinese each character, in a run
/// that states its language and in the deck's own where the run states none.
#[test]
fn the_words_of_every_east_asian_language_are_told_apart() {
    let after = |text: &str, run: Option<&str>, deck: Option<&str>| {
        let mut content = Node::new("R").child(text);
        if let Some(language) = run {
            content = content.prop("lang", language.into());
        }
        let shape = Node::new("Shape")
            .keyed("box")
            .prop("geometry", "rect".into())
            .child(Node::new("P").child(content));
        let shapes = [Child::from(shape), filled("other", &[(0.0, "Next")])];
        let call = animate(vec![fade(&[("build", "word".into())]), next()]);
        let xml = written(&shapes, &call, deck).unwrap_or_else(|f| panic!("{f:?}"));
        groups(&xml)[1]
    };
    for (language, text, words) in [
        ("ko-KR", "매출이 크게 늘었다", 3),
        ("ja-JP", "売上が増えた", 6),
        ("zh-CN", "销售额增长", 5),
        ("zh-TW", "銷售額增長", 5),
    ] {
        let end = 500 + 50 * (words - 1);
        assert_eq!(after(text, Some(language), None), end, "{language}");
        assert_eq!(after(text, None, Some(language)), end, "{language}");
        assert_eq!(
            after(text, Some(language), Some("en-US")),
            end,
            "{language}"
        );
    }
}

#[test]
fn paragraphs_play_as_effects_of_their_own_after_the_background() {
    let xml = followed(fade(&[("build", "paragraph".into())]), None);
    assert_eq!(
        parts(&xml),
        [
            played("background", "clickEffect", 0),
            played("paragraph 0", "clickEffect", 0),
            played("paragraph 1", "withEffect", 0),
            played("paragraph 2", "clickEffect", 0),
            played("shape", "afterEffect", 0),
        ]
    );
    assert_eq!(groups(&xml), [0, 0, 0, 500]);
    let entries = build_entries(&xml);
    assert!(
        entries[0].ends_with(r#"grpId="0" build="p" animBg="1"/>"#),
        "{entries:?}"
    );
    assert_eq!(quoted(&xml, "grpId=\"")[..4], ["0"; 4]);

    // Each paragraph after the one before it, on one click.
    let after = [
        ("build", "paragraph".into()),
        ("start", "afterPrevious".into()),
        ("delay", n(0.25)),
    ];
    let xml = followed(fade(&after), None);
    assert_eq!(
        parts(&xml)[..4],
        [
            played("background", "afterEffect", 250),
            played("paragraph 0", "afterEffect", 250),
            played("paragraph 1", "withEffect", 250),
            played("paragraph 2", "afterEffect", 250),
        ]
    );
    assert_eq!(groups(&xml), [0, 750, 1500, 2250]);
}

#[test]
fn paragraphs_a_gap_apart_start_with_the_first() {
    let gap = |gap: Prop| {
        followed(
            fade(&[
                ("build", "paragraph".into()),
                ("gap", gap),
                ("delay", n(0.1)),
            ]),
            None,
        )
    };
    let xml = gap(n(0.3));
    assert_eq!(
        parts(&xml)[..4],
        [
            played("background", "clickEffect", 100),
            played("paragraph 0", "withEffect", 100),
            played("paragraph 1", "withEffect", 100),
            played("paragraph 2", "withEffect", 400),
        ]
    );
    assert_eq!(groups(&xml), [0, 900]);
    assert!(build_entries(&xml)[0].contains(r#"build="p""#));
    // A share of the pass is written as the time it takes.
    assert_eq!(parts(&gap("20%".into()))[3].2, 200);
    // With no gap every part starts at once, which the build list says.
    let xml = gap(n(0.0));
    assert_eq!(parts(&xml)[3], played("paragraph 2", "withEffect", 100));
    assert!(build_entries(&xml)[0].contains(r#"build="allAtOnce" animBg="1""#));
}

#[test]
fn a_shape_without_a_fill_plays_its_paragraphs_alone_and_an_empty_one_not_at_all() {
    let text = [(0.0, "One"), (0.0, ""), (1.0, "Two"), (0.0, "Three")];
    let shapes = [shape("box", &text, false)];
    let call = animate(vec![fade(&[("build", "paragraph".into())])]);
    let xml = written(&shapes, &call, None).unwrap_or_else(|f| panic!("{f:?}"));
    assert_eq!(
        parts(&xml),
        [
            played("paragraph 0", "clickEffect", 0),
            played("paragraph 2", "withEffect", 0),
            played("paragraph 3", "clickEffect", 0),
        ]
    );
    assert!(build_entries(&xml)[0].ends_with(r#"grpId="0" build="p"/>"#));
    // A shape with no text has no paragraphs to play by.
    let empty = [shape("box", &[(0.0, "")], true)];
    let refused = written(&empty, &call, None).expect_err("a shape without text");
    assert!(
        refused[0].message.contains("box holds no text"),
        "{refused:?}"
    );
    let line = [Child::from(Node::new("Connector").keyed("box"))];
    let refused = written(&line, &call, None).expect_err("a line");
    assert!(
        refused[0].message.contains("box holds no text"),
        "{refused:?}"
    );
}

#[test]
fn a_gap_without_a_build_and_an_unknown_build_are_refused() {
    for (props, named) in [
        (vec![("gap", n(0.2))], "gap"),
        (vec![("build", "sentence".into())], "build is"),
        (
            vec![("build", "word".into()), ("gap", n(-1.0))],
            "at least 0",
        ),
    ] {
        let message = refused(&props);
        assert!(message.contains(named), "{props:?}: {message}");
    }
}

#[test]
fn a_build_reads_back_from_the_timing_it_writes() {
    let shapes = [filled("box", &TEXT), filled("other", &[(0.0, "Next")])];
    let paragraph = || ("build", "paragraph".into());
    for props in [
        vec![("build", "word".into())],
        vec![("build", "letter".into()), ("gap", "2.5%".into())],
        vec![("build", "word".into()), ("gap", n(0.2))],
        vec![paragraph()],
        vec![paragraph(), ("start", "afterPrevious".into())],
        vec![paragraph(), ("gap", n(0.3)), ("delay", n(0.1))],
        vec![paragraph(), ("gap", n(0.0))],
        vec![paragraph(), ("trigger", "other".into())],
        vec![
            paragraph(),
            ("duration", n(1.0)),
            ("repeat", n(2.0)),
            ("rewind", Prop::Bool(true)),
        ],
    ] {
        let call = animate(vec![fade(&props), effect("Zoom", &[])]);
        // An effect of the slide's own sequence stands before a triggered one.
        let read = read_from(&shapes, &call, None);
        let expected = match props.iter().any(|(name, _)| *name == "trigger") {
            true => animate(vec![effect("Zoom", &[]), fade(&props)]),
            false => call,
        };
        assert_eq!(read, expected, "{props:?}");
    }
}

/// The parts of a build PowerPoint is asked to start with the previous effect: the background
/// does, and the paragraphs wait for clicks.
#[test]
fn parts_that_start_unlike_each_other_are_kept_one_by_one() {
    let shapes = [filled("box", &TEXT)];
    let paragraph = |i: f64| {
        object([(
            "txEl",
            object([("pRg", object([("st", n(i)), ("end", n(i))]))]),
        )])
    };
    let call = animate(vec![
        kept_part(object([("bg", Prop::Bool(true))]), "withPrevious"),
        kept_part(paragraph(0.0), "onClick"),
        kept_part(paragraph(1.0), "withPrevious"),
        kept_part(paragraph(2.0), "onClick"),
    ]);
    let xml = written(&shapes, &call, None).unwrap_or_else(|f| panic!("{f:?}"));
    assert_eq!(
        parts(&xml),
        [
            played("background", "withEffect", 0),
            played("paragraph 0", "clickEffect", 0),
            played("paragraph 1", "withEffect", 0),
            played("paragraph 2", "clickEffect", 0),
        ]
    );
    assert_eq!(build_entries(&xml).len(), 1, "{xml}");
    assert!(build_entries(&xml)[0].ends_with(r#"grpId="0" build="p" animBg="1"/>"#));
    assert_eq!(quoted(&xml, "grpId=\"")[..4], ["0"; 4]);
    let read = read_from(&shapes, &call, None);
    let kept = |child: &Child| matches!(child, Child::Node(n) if n.component == "Kept");
    assert_eq!(read.children.len(), 4);
    assert!(read.children.iter().all(kept), "{read:?}");
    assert_eq!(written(&shapes, &read, None), Ok(xml));
}

/// A `Kept` that fades the part `part` of the shape `box` in.
fn kept_part(part: Prop, start: &str) -> Node {
    let timing = registry()
        .expand(&animate(vec![fade(&[])]))
        .unwrap_or_else(|f| panic!("{f}"));
    let mut ctn = effect_node(&Prop::Object(timing.props)).expect("an effect");
    point(&mut ctn, &part);
    Node::new("Kept")
        .prop("effect", object([("cTn", ctn)]))
        .prop("start", start.into())
}

/// The first effect's time node under `value`, without its number and start.
fn effect_node(value: &Prop) -> Option<Prop> {
    match value {
        Prop::Object(o) if o.contains_key("presetClass") => {
            let mut own = o.clone();
            for name in ["id", "nodeType"] {
                own.remove(name);
            }
            Some(Prop::Object(own))
        }
        Prop::Object(o) => o.values().find_map(effect_node),
        Prop::List(items) => items.iter().find_map(effect_node),
        _ => None,
    }
}

/// Points every behaviour under `value` at the part `part` of its shape.
fn point(value: &mut Prop, part: &Prop) {
    match value {
        Prop::Object(o) => {
            if let (Some(Prop::Object(shape)), Prop::Object(part)) = (o.get_mut("spTgt"), part) {
                shape.extend(part.clone());
            }
            o.values_mut().for_each(|v| point(v, part));
        }
        Prop::List(items) => items.iter_mut().for_each(|v| point(v, part)),
        _ => {}
    }
}

#[test]
fn a_text_played_by_paragraph_keeps_the_kinds_of_its_steps() {
    let shapes = [filled("box", &TEXT)];
    let by_paragraph = effect("Fade", &[("build", "paragraph".into())]);
    let call = animate(vec![by_paragraph]).prop("groupKinds", Prop::Bool(true));
    let xml = written(&shapes, &call, None).unwrap_or_else(|f| panic!("{f:?}"));
    let clicks = |kind: &str| xml.matches(&format!("nodeType=\"{kind}\"")).count();
    assert!(clicks("clickEffect") > 1, "{xml}");
    assert_eq!(clicks("clickPar"), clicks("clickEffect"), "{xml}");
    assert_eq!(read_from(&shapes, &call, None), call);
}
