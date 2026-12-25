//! Looks of the older format as PowerPoint 16.114 reads them: the properties are those it wrote
//! for a deck of its own (`testing/powerpoint-probes/binary-ppt`, deck `old-looks`).

use super::{line_xml, recolored, shade_xml, shadow_xml};
use crate::binary::escher::Props;
use crate::binary::record::{Record, kind};
use crate::binary::sheet::Shape;
use crate::binary::test_records::{Listed, record};

/// A property table of the numbers `simple` and of the arrays `complex`.
fn props(simple: &[(u16, u32)], complex: &[(u16, &[u8])]) -> Props {
    let mut table = Vec::new();
    for (id, value) in simple {
        table.extend(id.to_le_bytes());
        table.extend(value.to_le_bytes());
    }
    for (id, data) in complex {
        table.extend((0x8000 | id).to_le_bytes());
        table.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
    }
    for (_, data) in complex {
        table.extend(*data);
    }
    let count = u16::try_from(simple.len() + complex.len()).unwrap();
    let table = record(3, count, kind::FOPT, &table);
    Props::read(&Record::read(&table).unwrap().0)
}

fn shade(simple: &[(u16, u32)], stops: Option<&[u8]>, ty: u32) -> String {
    let listed = Listed::default();
    let complex: Vec<(u16, &[u8])> = stops.map(|stops| (0x0197, stops)).into_iter().collect();
    shade_xml(&props(simple, &complex), &listed.context(1 << 20), ty)
}

fn shadow(simple: &[(u16, u32)]) -> String {
    let listed = Listed::default();
    let mut stated = vec![(0x0201, 0x80), (0x0204, 0x8000), (0x023F, 0x0003_0002)];
    stated.extend(simple);
    shadow_xml(&props(&stated, &[]), &listed.context(1 << 20))
}

/// A colour of a shade between its ends: the colour, and its place in parts of 65536.
fn listed_colours(colours: &[(u32, u32)]) -> Vec<u8> {
    let count = u16::try_from(colours.len()).unwrap();
    let mut out: Vec<u8> = [count, count, 8]
        .iter()
        .flat_map(|n| n.to_le_bytes())
        .collect();
    for (colour, at) in colours {
        out.extend(colour.to_le_bytes());
        out.extend(at.to_le_bytes());
    }
    out
}

const RED: u32 = 0xFF;
const YELLOW: u32 = 0xFFFF;
const BLUE: u32 = 0x00FF_0000;

#[test]
fn a_shade_runs_from_the_fill_s_colour_to_the_back_s() {
    let ends = [
        (0x0181, RED),
        (0x0183, BLUE),
        (0x018B, 0x002D_0000),
        (0x018C, 100),
    ];
    assert_eq!(
        shade(&ends, None, 7),
        "<a:gradFill rotWithShape=\"0\"><a:gsLst><a:gs pos=\"0\"><a:srgbClr val=\"FF0000\"/></a:gs><a:gs pos=\"100000\"><a:srgbClr val=\"0000FF\"/></a:gs></a:gsLst><a:lin ang=\"2700000\" scaled=\"1\"/></a:gradFill>"
    );
}

#[test]
fn the_colours_a_shade_lists_stand_at_their_places() {
    let ends = [
        (0x0181, RED),
        (0x0183, BLUE),
        (0x018C, 100),
        (0x01BF, 0x0020_0020),
    ];
    let places = |xml: &str| -> Vec<String> {
        xml.split("<a:gs pos=\"")
            .skip(1)
            .map(|stop| {
                let (at, rest) = stop.split_once('"').unwrap();
                let colour = rest.split("val=\"").nth(1).unwrap();
                format!("{at} {}", &colour[..6])
            })
            .collect()
    };
    let xml = shade(
        &ends,
        Some(&listed_colours(&[
            (RED, 0),
            (YELLOW, 0x3333),
            (BLUE, 0x0001_0000),
        ])),
        4,
    );
    assert!(xml.contains("rotWithShape=\"1\""), "{xml}");
    assert_eq!(places(&xml), ["0 FF0000", "20000 FFFF00", "100000 0000FF"]);
    // A list that ends before the shade does is closed by the back colour.
    let xml = shade(&ends, Some(&listed_colours(&[(RED, 0), (RED, 0x3333)])), 4);
    assert_eq!(places(&xml), ["0 FF0000", "20000 FF0000", "100000 0000FF"]);
}

#[test]
fn a_damaged_list_of_colours_gives_places_in_order() {
    // Places that fall and leave the shade, and a count past the data.
    let mut colours = listed_colours(&[
        (RED, 0x8000),
        (YELLOW, 0x4000),
        (BLUE, 0x7FFF_FFFF),
        (RED, 0xFFFF_FFFF),
    ]);
    colours[0] = 0xFF;
    colours[1] = 0xFF;
    let xml = shade(&[(0x018C, 100)], Some(&colours), 4);
    let places: Vec<&str> = xml
        .split("<a:gs pos=\"")
        .skip(1)
        .filter_map(|stop| stop.split('"').next())
        .collect();
    assert_eq!(places, ["0", "50000", "50000", "100000", "100000"]);
}

#[test]
fn a_shadow_stands_off_by_its_two_distances() {
    assert_eq!(
        shadow(&[(0x0205, 0xFFFF_2D86), (0x0206, 0xD27A), (0x021C, 76_200)]),
        "<a:effectLst><a:outerShdw blurRad=\"76200\" dist=\"76201\" dir=\"8100000\" algn=\"ctr\" rotWithShape=\"0\"><a:srgbClr val=\"800000\"><a:alpha val=\"50000\"/></a:srgbClr></a:outerShdw></a:effectLst>"
    );
    // One that is off, though it states how it looks.
    assert_eq!(shadow(&[(0x023F, 0x0003_0000)]), "");
}

#[test]
fn a_shadow_that_leans_states_its_scale_and_its_slant() {
    let leaning = [
        (0x0200, 2),
        (0x0205, 0),
        (0x0206, 0),
        (0x020A, 0xFFFF_224C),
        (0x020C, 0x8000),
        (0x0210, 0xFFFF_8000),
        (0x0211, 0x8000),
    ];
    let xml = shadow(&leaning);
    assert!(
        xml.contains("<a:outerShdw sy=\"50000\" kx=\"-2453608\" algn=\"bl\" rotWithShape=\"0\">"),
        "{xml}"
    );
}

#[test]
fn two_shadows_and_worked_edges_are_shadows_of_their_own() {
    let off = [(0x0205, 0xD27A), (0x0206, 0xD27A)];
    for (kind, preset) in [(1, "shdw13"), (5, "shdw17")] {
        let xml = shadow(&[&off[..], &[(0x0200, kind)]].concat());
        assert!(
            xml.starts_with(&format!(
                "<a:effectLst><a:prstShdw prst=\"{preset}\" dist=\"76201\" dir=\"2700000\">"
            )),
            "{xml}"
        );
    }
}

#[test]
fn lines_meet_as_their_shape_says_where_they_do_not() {
    let listed = Listed::default();
    let cx = listed.context(1 << 20);
    let line = |shape_type: u16, simple: &[(u16, u32)]| {
        let shape = Shape {
            shape_type,
            props: props(simple, &[]),
            ..Shape::default()
        };
        line_xml(&shape, &cx, true, "a:ln")
    };
    assert!(line(1, &[]).contains("<a:miter lim=\"800000\"/>"));
    assert!(line(34, &[]).contains("<a:miter lim=\"800000\"/>"));
    assert!(line(1, &[(0x01CC, 0x0002_0000)]).contains("<a:miter lim=\"200000\"/>"));
    assert!(line(1, &[(0x01D6, 0)]).contains("<a:bevel/>"));
    assert!(line(1, &[(0x01D6, 2)]).contains("<a:round/>"));
    for round in [3, 20, 32, 38] {
        assert!(line(round, &[]).contains("<a:round/>"), "{round}");
    }
    let ends = line(1, &[(0x01CB, 57_150), (0x01D7, 0), (0x01FF, 0x0040_0040)]);
    assert!(
        ends.starts_with("<a:ln w=\"57150\" cap=\"rnd\" algn=\"in\">"),
        "{ends}"
    );
}

#[test]
fn the_colours_of_a_picture_change_as_it_states() {
    let looks = |simple: &[(u16, u32)]| recolored(&props(simple, &[]));
    assert_eq!(looks(&[(0x013F, 0x0006_0000)]), "");
    assert_eq!(looks(&[(0x0109, 0x2666)]), "<a:lum bright=\"30000\"/>");
    assert_eq!(
        looks(&[(0x0108, 0x0001_AAAB)]),
        "<a:lum contrast=\"40000\"/>"
    );
    assert_eq!(looks(&[(0x0108, 0x999A)]), "<a:lum contrast=\"-40000\"/>");
    assert_eq!(
        looks(&[(0x0108, 0x4CCD), (0x0109, 0x599A)]),
        "<a:lum bright=\"70000\" contrast=\"-70000\"/>"
    );
    assert_eq!(
        looks(&[(0x013F, 0x0006_0006)]),
        "<a:grayscl/><a:biLevel thresh=\"50000\"/>"
    );
    assert_eq!(
        looks(&[(0x0107, RED)]),
        "<a:clrChange><a:clrFrom><a:srgbClr val=\"FF0000\"/></a:clrFrom><a:clrTo><a:srgbClr val=\"FF0000\"><a:alpha val=\"0\"/></a:srgbClr></a:clrTo></a:clrChange>"
    );
}

#[test]
fn a_later_table_lays_only_the_booleans_it_states() {
    let mut under = props(&[(0x0201, 0x80), (0x023F, 0x0003_0002)], &[]);
    // PowerPoint states one more boolean of the shadow in a table of its own.
    under.merge(&props(&[(0x0201, 0x40), (0x023F, 0x0004_0000)], &[]));
    assert_eq!(under.get(0x0201), Some(0x40));
    assert_eq!(under.flag(0x023F, 1), Some(true));
    assert_eq!(under.flag(0x023F, 0), Some(false));
    assert_eq!(under.flag(0x023F, 2), Some(false));
    under.merge(&props(&[(0x023F, 0x0002_0000)], &[]));
    assert_eq!(under.flag(0x023F, 1), Some(false));
}
