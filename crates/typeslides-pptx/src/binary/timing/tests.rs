use super::{MAX_DEPTH, Timing, iterate, node_type, page_timing};
use crate::binary::record::{Record, kind};
use crate::binary::sheet::Shape;
use crate::binary::sounds::Sounds;
use crate::binary::test_records::{Listed, atom, container, string, tagged, words};
use crate::binary::unread::Left;
use crate::binary::xml::Rels;

/// A time node of the type `ty` that holds `records`.
fn node(ty: u32, records: &[Vec<u8>]) -> Vec<u8> {
    // Only the type is stated (`fGroupingTypeProperty`).
    let own = atom(
        kind::TIME_NODE_ATOM,
        &words(&[0, 0, ty, 0, 0, 0, 0, 1 << 3]),
    );
    container(kind::EXT_TIME_NODE, &[vec![own], records.to_vec()].concat())
}

/// A media node that plays the sound `id`.
fn plays(id: u32) -> Vec<u8> {
    let names = atom(kind::VISUAL_SHAPE_ATOM, &words(&[3, 2, id, 0, 0]));
    node(
        node_type::MEDIA,
        &[container(kind::TIME_CLIENT_VISUAL_ELEMENT, &[names])],
    )
}

/// A presentation that holds the sound 1, called `name`.
fn with_sound(name: &str) -> Vec<u8> {
    let sound = [
        string(0, name),
        string(2, "1"),
        atom(kind::SOUND_DATA, b"RIFF"),
    ];
    let list = container(kind::SOUND_COLLECTION, &[container(kind::SOUND, &sound)]);
    container(kind::DOCUMENT, &[list])
}

/// The timing of a page whose timeline begins with the node `root`, written with `listed` in at
/// most `cap` bytes; how many animations were left out, and whether the writing went past `cap`.
fn timing(root: Vec<u8>, listed: &Listed<'_>, cap: usize) -> (String, usize, bool) {
    let page = container(kind::SLIDE, &[tagged("___PPT10", &[root])]);
    let (page, _) = Record::read(&page).unwrap();
    let cx = listed.context(cap);
    let xml = page_timing(&page, &[], &cx, &mut Rels::default());
    let left = cx.left.borrow().get(&Left::Animation).copied();
    (xml, left.unwrap_or(0), cx.exceeded.get())
}

#[test]
fn nodes_nested_past_the_deepest_are_counted_and_left_out() {
    let mut root = node(node_type::PARALLEL, &[]);
    for _ in 0..2_000 {
        root = node(node_type::PARALLEL, &[root]);
    }
    let (xml, left, _) = timing(root, &Listed::default(), 1 << 20);
    assert_eq!((xml.as_str(), left), ("", 1));
}

#[test]
fn a_node_within_the_depth_keeps_what_it_plays() {
    let sounds = with_sound("a & b");
    let (doc, _) = Record::read(&sounds).unwrap();
    let listed = Listed {
        sounds: Sounds::read(&doc),
        ..Listed::default()
    };
    let mut root = plays(1);
    for _ in 0..MAX_DEPTH - 1 {
        root = node(node_type::PARALLEL, &[root]);
    }
    let (xml, left, _) = timing(root.clone(), &listed, 1 << 20);
    assert_eq!(left, 0);
    assert!(
        xml.contains("<p:sndTgt r:embed=\"rId1\" name=\"a &amp; b\"/>"),
        "{xml}"
    );
    let (xml, left, _) = timing(node(node_type::PARALLEL, &[root]), &listed, 1 << 20);
    assert_eq!((xml.as_str(), left), ("", 1));
    // A sound the presentation does not hold.
    let (xml, left, _) = timing(node(node_type::PARALLEL, &[plays(2)]), &listed, 1 << 20);
    assert_eq!((xml.as_str(), left), ("", 1));
}

#[test]
fn a_long_name_many_nodes_repeat_ends_the_writing_at_what_the_part_may_hold() {
    let sounds = with_sound(&"&".repeat(10_000));
    let (doc, _) = Record::read(&sounds).unwrap();
    let listed = Listed {
        sounds: Sounds::read(&doc),
        ..Listed::default()
    };
    let cap = 1 << 20;
    let root = node(node_type::PARALLEL, &vec![plays(1); 20_000]);
    let (xml, _, exceeded) = timing(root, &listed, cap);
    assert!(exceeded);
    assert!(xml.len() < 2 * cap, "{} bytes", xml.len());
}

#[test]
fn the_pause_between_letters_is_a_number_an_attribute_can_hold() {
    let pause = |interval: f32, percent: u32| {
        let stated = words(&[interval.to_bits(), 2, 1, percent, 0b1111]);
        let data = atom(kind::TIME_ITERATE_DATA, &stated);
        let (record, _) = Record::read(&data).unwrap();
        iterate(&record)
    };
    assert_eq!(
        pause(0.025, 0),
        "<p:iterate type=\"lt\"><p:tmAbs val=\"25\"/></p:iterate>"
    );
    assert_eq!(
        pause(10.0, 1),
        "<p:iterate type=\"lt\"><p:tmPct val=\"10000\"/></p:iterate>"
    );
    for (stated, held) in [
        (f32::NAN, "0"),
        (f32::INFINITY, "0"),
        (-5.0, "0"),
        (f32::MAX, "2147483647"),
    ] {
        let xml = pause(stated, 0);
        assert!(xml.contains(&format!("val=\"{held}\"")), "{stated}: {xml}");
    }
}

#[test]
fn a_diagram_appears_the_way_its_build_states() {
    let shapes = [Shape {
        spid: 5,
        ..Shape::default()
    }];
    let listed = Listed::default();
    let cx = listed.context(1 << 20);
    let built = |shape: u32, way: u32| {
        let build = atom(0x2B03, &words(&[2, 3, shape, 0]));
        let how = atom(0x2B07, &words(&[way]));
        let data = container(kind::DIAGRAM_BUILD, &[build, how]);
        let (record, _) = Record::read(&data).unwrap();
        let mut out = String::new();
        Timing::new(&shapes, &cx, &mut Rels::default()).build(&mut out, &record);
        out
    };
    assert_eq!(
        built(5, 4),
        "<p:bldDgm spid=\"5\" grpId=\"3\" bld=\"breadthByLvl\"/>"
    );
    assert_eq!(built(5, 17), "<p:bldDgm spid=\"5\" grpId=\"3\"/>");
    // A shape the page does not hold has no build.
    assert_eq!(built(6, 4), "");
}
