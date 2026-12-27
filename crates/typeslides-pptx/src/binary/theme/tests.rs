use super::*;
use crate::binary::test_records::{container, record, string};

/// Black on white with PowerPoint's own fill and accent, and white on teal.
const LIGHT: Scheme = [
    [0xFF, 0xFF, 0xFF],
    [0, 0, 0],
    [0x80, 0x80, 0x80],
    [0, 0, 0],
    [0xBB, 0xE0, 0xE3],
    [0x33, 0x33, 0x99],
    [0, 0x99, 0x99],
    [0x99, 0xCC, 0],
];
const DARK: Scheme = [
    [0, 0x80, 0x80],
    [0xFF, 0xFF, 0xFF],
    [0, 0x5A, 0x58],
    [0xFF, 0xFF, 0x99],
    [0, 0x64, 0x62],
    [0x6D, 0x6F, 0xC7],
    [0, 0xFF, 0xFF],
    [0, 0xFF, 0],
];

fn atom(instance: u16, scheme: &Scheme) -> Vec<u8> {
    let colors: Vec<u8> = scheme
        .iter()
        .flat_map(|[r, g, b]| [*r, *g, *b, 0])
        .collect();
    record(0, instance, kind::COLOR_SCHEME_ATOM, &colors)
}

/// The theme of a master with `children`, whose own colours are `own`.
fn theme(children: &[Vec<u8>], own: &Scheme) -> String {
    let master = container(kind::MAIN_MASTER, children);
    let design = Design::read(&Record::read(&master).unwrap().0);
    theme_xml(&design, own, &Fonts::default(), &[])
}

#[test]
fn the_derived_accents_are_the_ones_powerpoint_writes() {
    // PowerPoint 16.114's conversions of Apache POI's text_shapes.ppt.
    let light = scheme_xml(&LIGHT, "a");
    for (tag, color) in [
        ("accent3", "FFFFFF"),
        ("accent4", "000000"),
        ("accent5", "DAEDEF"),
        ("accent6", "2D2D8A"),
    ] {
        let stated = format!("<a:{tag}><a:srgbClr val=\"{color}\"/></a:{tag}>");
        assert!(light.contains(&stated), "{stated}: {light}");
    }
}

#[test]
fn a_scheme_with_a_dark_background_exchanges_the_dark_and_the_light_colours() {
    assert!(color_map(&LIGHT).starts_with("bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" "));
    assert!(color_map(&DARK).starts_with("bg1=\"dk2\" tx1=\"lt1\" bg2=\"dk1\" tx2=\"lt2\" "));
    // PowerPoint 16.114's conversion of Apache POI's bullets.ppt.
    let dark = scheme_xml(&DARK, "a");
    for (tag, color) in [
        ("dk1", "005A58"),
        ("lt1", "FFFFFF"),
        ("dk2", "008080"),
        ("lt2", "FFFF99"),
        ("accent3", "AAC0C0"),
        ("accent4", "DADADA"),
        ("accent5", "AAB8B7"),
        ("accent6", "6264B4"),
    ] {
        let stated = format!("<a:{tag}><a:srgbClr val=\"{color}\"/></a:{tag}>");
        assert!(dark.contains(&stated), "{stated}: {dark}");
    }
}

#[test]
fn the_schemes_are_named_by_the_design_and_their_place_in_its_list() {
    let name = string(2, "Slope & Sky");
    let own = atom(1, &DARK);
    let children = [atom(6, &LIGHT), atom(6, &DARK), own.clone(), name.clone()];
    let xml = theme(&children, &DARK);
    assert!(
        xml.contains(" name=\"Slope &amp; Sky\"><a:themeElements>"),
        "{xml}"
    );
    let own_name = "<a:themeElements><a:clrScheme name=\"Slope &amp; Sky 2\">";
    assert!(xml.contains(own_name), "{xml}");
    let (_, further) = xml.split_once("<a:extraClrSchemeLst>").unwrap();
    assert_eq!(
        further.matches("<a:extraClrScheme>").count(),
        2,
        "{further}"
    );
    assert!(
        further.contains("<a:clrScheme name=\"Slope &amp; Sky 1\">"),
        "{further}"
    );
    // A scheme the list lacks has no name, and a master that offers none has its own alone.
    let unnamed = "<a:themeElements><a:clrScheme name=\"\">";
    let xml = theme(&[atom(6, &LIGHT), own.clone(), name.clone()], &DARK);
    assert!(xml.contains(unnamed), "{xml}");
    let xml = theme(&[own, name], &DARK);
    assert!(xml.contains(unnamed), "{xml}");
    assert!(
        xml.contains("<a:extraClrSchemeLst></a:extraClrSchemeLst>"),
        "{xml}"
    );
}

#[test]
fn a_design_is_read_within_its_bounds() {
    let long = string(2, &"a".repeat(NAME + 1));
    let short = record(0, 6, kind::COLOR_SCHEME_ATOM, &[0; 30]);
    let xml = theme(&[long, short], &LIGHT);
    assert!(xml.contains(&format!(" name=\"{UNNAMED}\"")), "{xml}");
    assert!(!xml.contains("<a:extraClrScheme>"), "{xml}");
    let many: Vec<Vec<u8>> = (0..=SCHEMES).map(|_| atom(6, &LIGHT)).collect();
    let xml = theme(&many, &LIGHT);
    assert_eq!(xml.matches("<a:extraClrScheme>").count(), SCHEMES);
}
