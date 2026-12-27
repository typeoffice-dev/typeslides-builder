use super::*;
use crate::binary::DEFAULT_SCHEME;
use crate::binary::record::{Record, kind};
use crate::binary::sheet::Scheme;
use crate::binary::test_records::record;

/// Properties that state `values`.
fn props(values: &[(u16, u32)]) -> Props {
    let mut table = Vec::new();
    for (id, value) in values {
        table.extend(id.to_le_bytes());
        table.extend(value.to_le_bytes());
    }
    let table = record(3, values.len().try_into().unwrap(), kind::FOPT, &table);
    Props::read(&Record::read(&table).unwrap().0)
}

/// The colour of the shadow of `letters` on a ground of the channels `ground`.
fn shadow(ground: [u8; 3], letters: TextColor) -> String {
    let mut scheme: Scheme = DEFAULT_SCHEME;
    scheme[2] = [0x88, 0xAA, 0xCC];
    let behind = Backdrop {
        ground: Tone::of(ground),
        letters: TextColor::Scheme(1),
    };
    let xml = behind.shadow(Some(letters), &Colors::Named(&scheme));
    let (_, rest) = xml.split_once("<a:srgbClr val=\"").unwrap();
    rest.split_once('"').unwrap().0.to_string()
}

/// As PowerPoint 16.114 converts texts in shadow on grounds and in colours of every kind.
#[test]
fn a_shadow_stands_out_from_its_ground_and_from_the_letters() {
    let (white, black, red) = (
        TextColor::Rgb(0xF0, 0xF0, 0xF0),
        TextColor::Rgb(0x0F, 0x0F, 0x0F),
        TextColor::Rgb(0xFF, 0, 0),
    );
    for (ground, letters, expected) in [
        ([0xF0; 3], white, "C0C0C0"),
        ([0xFF; 3], black, "C0C0C0"),
        ([0xFF; 3], red, "C0C0C0"),
        ([0x0F; 3], white, "88AACC"),
        ([0; 3], black, "FFFFFF"),
        ([0; 3], red, "FFFFFF"),
        ([0xF0, 0xF0, 0xEF], white, "000000"),
        ([0x10, 0, 0], white, "000000"),
        ([0x10, 0x20, 0x40], black, "FFFFFF"),
        ([0x10, 0x20, 0x40], red, "000000"),
        ([0x10, 0x20, 0x40], TextColor::Rgb(0x10, 0, 0), "000000"),
        ([0x10, 0x20, 0x40], TextColor::Scheme(1), "FFFFFF"),
    ] {
        assert_eq!(shadow(ground, letters), expected, "{ground:?} {letters:?}");
    }
}

#[test]
fn letters_that_state_no_colour_have_that_of_their_style() {
    let colors = Colors::Named(&DEFAULT_SCHEME);
    let behind = |letters| Backdrop {
        ground: Tone::Between,
        letters,
    };
    let shadow = |letters| behind(letters).shadow(None, &colors);
    assert!(shadow(TextColor::Rgb(0, 0, 0)).contains("\"FFFFFF\""));
    assert!(shadow(TextColor::Rgb(0, 0, 0x80)).contains("\"000000\""));
}

#[test]
fn a_fill_counts_by_its_own_colour_and_a_pattern_by_the_one_behind_its_marks() {
    let colors = Colors::Named(&DEFAULT_SCHEME);
    let of = |values: &[(u16, u32)], filled| Tone::of_fill(&props(values), filled, &colors);
    let (filled, unfilled) = (0x0010_0010, 0x0010_0000);
    let blue = (prop::FILL_COLOR, 0x0040_2010);
    let black = (prop::FILL_BACK_COLOR, 0);
    let on = (prop::FILL_BOOLEANS, filled);
    assert_eq!(of(&[blue, on], false), Some(Tone::Between));
    assert_eq!(of(&[blue], true), Some(Tone::Between));
    assert_eq!(of(&[blue], false), None);
    assert_eq!(of(&[blue, (prop::FILL_BOOLEANS, unfilled)], true), None);
    // A fill that states no colour is white.
    assert_eq!(of(&[], true), Some(Tone::White));
    assert_eq!(
        of(&[(prop::FILL_TYPE, 7), blue, black], true),
        Some(Tone::Between)
    );
    assert_eq!(
        of(&[(prop::FILL_TYPE, 1), blue, black], true),
        Some(Tone::Black)
    );
    // A fill that is the page's shows what stands behind the shape.
    assert_eq!(of(&[(prop::FILL_TYPE, 9), blue, on], true), None);
}

#[test]
fn a_page_without_a_ground_of_its_own_has_the_schemes() {
    let mut scheme: Scheme = DEFAULT_SCHEME;
    scheme[0] = [0; 3];
    let colors = Colors::Named(&scheme);
    assert_eq!(Tone::of_page(None, &colors), Tone::Black);
    let white = props(&[(prop::FILL_COLOR, 0x00FF_FFFF)]);
    assert_eq!(Tone::of_page(Some(&white), &colors), Tone::White);
    // Scheme colours count by what the page's scheme says they are.
    let of_the_scheme = props(&[(prop::FILL_COLOR, 0x0800_0000)]);
    assert_eq!(Tone::of_page(Some(&of_the_scheme), &colors), Tone::Black);
}
