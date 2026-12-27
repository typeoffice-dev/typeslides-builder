//! The transitions of PowerPoint's gallery: each option writes the element it is stated as,
//! and a slide's transition is known again as the option it shows.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use typecore_ooxml::read_fragment;
use typecore_registry::{Node, Prop};
use typeslides_model::schema::p;
use typeslides_registry::{
    PRESENTATION_COMPONENTS, Registry, transition_preset, transition_presets, transition_shown,
};

const NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main" xmlns:p159="http://schemas.microsoft.com/office/powerpoint/2015/09/main""#;

fn transition(inner: &str) -> p::SlideTransition {
    read_fragment(format!("<p:transition {NS}>{inner}</p:transition>").as_bytes()).expect(inner)
}

/// The gallery's name for what `inner` draws, and its option's.
fn shown(inner: &str) -> Option<(&'static str, &'static str)> {
    transition_shown(&transition(inner)).map(|(p, option)| (p.name, p.options[option].name))
}

/// The transition the writer makes of the `transition` prop holding `entry`.
fn written(entry: (String, Prop)) -> p::SlideTransition {
    let node = Node::new("SlideTransition").prop(&entry.0, entry.1);
    let (xml, _) = Registry::new(&PRESENTATION_COMPONENTS)
        .xml_from_node("p:CT_SlideTransition", "p:transition", &node)
        .unwrap_or_else(|findings| panic!("{findings:#?}"));
    read_fragment(xml.as_bytes()).expect("reads")
}

#[test]
fn every_option_is_written_as_the_transition_it_is_known_by() {
    for preset in transition_presets() {
        assert!(preset.usual < preset.options.len(), "{}", preset.name);
        for (place, option) in preset.options.iter().enumerate() {
            let back = written(option.entry().expect(option.name));
            let drawn = option.transition().expect(option.name);
            for transition in [&back, &drawn] {
                assert_eq!(
                    transition_shown(transition).map(|(p, o)| (p.name, o)),
                    Some((preset.name, place)),
                    "{} {}",
                    preset.name,
                    option.name
                );
            }
        }
    }
}

#[test]
fn every_transition_and_every_option_of_one_has_a_name_of_its_own() {
    let names: BTreeSet<&str> = transition_presets().iter().map(|p| p.name).collect();
    assert_eq!(names.len(), transition_presets().len());
    for preset in transition_presets() {
        let options: BTreeSet<&str> = preset.options.iter().map(|o| o.name).collect();
        assert_eq!(options.len(), preset.options.len(), "{}", preset.name);
        // The menu names what can be chosen; a transition with one way to draw names none.
        assert_eq!(
            options.contains(""),
            preset.options.len() == 1,
            "{}",
            preset.name
        );
        assert_eq!(
            transition_preset(preset.name).map(|p| p.name),
            Some(preset.name)
        );
    }
}

/// What PowerPoint 16.114 wrote for each tile of its gallery and each row of a tile's options
/// (`testing/powerpoint-probes/transition-gallery`).
const READINGS: &str =
    include_str!("../../../testing/powerpoint-probes/transition-gallery/readings.json");

#[test]
fn every_option_lasts_as_long_as_powerpoint_plays_it_once_picked() {
    let readings: Vec<Value> = serde_json::from_str(READINGS).expect("readings");
    let mut read = BTreeSet::new();
    for reading in &readings {
        let xml = reading["xml"].as_str().expect("an element");
        let (preset, option) = transition_shown(&transition(xml)).expect(xml);
        let length = reading["duration"].as_u64();
        assert_eq!(length, Some(u64::from(preset.length(option))), "{xml}");
        // A tile alone brings its transition's usual option.
        if reading["row"].is_null() {
            assert_eq!(option, preset.usual, "{xml}");
        }
        read.insert((preset.name, option));
    }
    for preset in transition_presets() {
        for (place, option) in preset.options.iter().enumerate() {
            let is_read = read.contains(&(preset.name, place));
            assert!(is_read, "{} {}", preset.name, option.name);
        }
    }
}

#[test]
fn an_attribute_left_out_shows_the_option_the_schema_gives_it() {
    for (inner, expected) in [
        (r#"<p:push/>"#, ("push", "fromRight")),
        (r#"<p:push dir="l"/>"#, ("push", "fromRight")),
        (r#"<p:split/>"#, ("split", "horizontalOut")),
        (
            r#"<p:split orient="horz" dir="out"/>"#,
            ("split", "horizontalOut"),
        ),
        (r#"<p:strips dir="lu"/>"#, ("wipe", "fromBottomRight")),
        (r#"<p14:prism/>"#, ("cube", "fromRight")),
        (
            r#"<p14:prism dir="l" isContent="0" isInverted="true"/>"#,
            ("box", "fromRight"),
        ),
        (
            r#"<p14:glitter pattern="hexagon"/>"#,
            ("glitter", "hexagonsFromRight"),
        ),
        (r#"<p14:shred dir="in"/>"#, ("shred", "stripsIn")),
        (
            r#"<p15:prstTrans prst="origami" invX="0"/>"#,
            ("origami", "left"),
        ),
        (r#"<p159:morph option="byChar"/>"#, ("morph", "characters")),
    ] {
        assert_eq!(shown(inner), Some(expected), "{inner}");
    }
}

#[test]
fn a_transition_the_gallery_does_not_hold_shows_none_of_it() {
    for inner in [
        "",
        r#"<p:sndAc><p:endSnd/></p:sndAc>"#,
        r#"<p15:prstTrans prst="unknownPreset"/>"#,
        r#"<p15:prstTrans prst="curtains" invX="1"/>"#,
    ] {
        assert_eq!(shown(inner), None, "{inner}");
    }
}

#[test]
fn an_options_entry_is_the_transition_props() {
    let entry = |preset: &str, option: &str| {
        transition_preset(preset)
            .and_then(|p| p.options.iter().find(|o| o.name == option))
            .and_then(|o| o.entry())
    };
    assert_eq!(
        entry("fade", "smoothly"),
        Some(("fade".into(), Prop::Bool(true)))
    );
    assert_eq!(
        entry("push", "fromBottom"),
        Some((
            "push".into(),
            Prop::Object(BTreeMap::from([("dir".into(), Prop::String("u".into()))]))
        ))
    );
    assert_eq!(
        entry("cut", "throughBlack"),
        Some((
            "cut".into(),
            Prop::Object(BTreeMap::from([("thruBlk".into(), Prop::Bool(true))]))
        ))
    );
}
