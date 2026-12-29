use super::*;
use crate::binary::test_records::{atom, container, record, tagged, words};

fn halves(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// A level numbered by the scheme `scheme` from `first`, whose characters state nothing.
fn numbered(scheme: u16, first: u16) -> Vec<u8> {
    [
        words(&[0x0300_0000]),
        halves(&[1, scheme, first]),
        words(&[0]),
    ]
    .concat()
}

/// A level whose characters state the further fonts `east_asian` and `complex`.
fn with_fonts(east_asian: u16, complex: u16) -> Vec<u8> {
    [words(&[0x0300_0000]), halves(&[east_asian, complex])].concat()
}

/// The style of text type `ty` as an atom of `kind`, which says to have `count` levels.
fn style(kind: u16, ty: u16, count: u16, levels: &[Vec<u8>]) -> Vec<u8> {
    record(0, ty, kind, &[halves(&[count]), levels.concat()].concat())
}

fn read(records_9: &[Vec<u8>], records_10: &[Vec<u8>]) -> FurtherStyles {
    let holder = container(
        kind::DOC_INFO_LIST,
        &[tagged("___PPT9", records_9), tagged("___PPT10", records_10)],
    );
    FurtherStyles::read(&Record::read(&holder).unwrap().0)
}

fn levels(count: usize) -> MasterStyle {
    MasterStyle {
        levels: vec![(Para::default(), Chars::default()); count],
        ..MasterStyle::default()
    }
}

fn marks(style: &MasterStyle) -> Vec<Option<Mark>> {
    style.levels.iter().map(|(para, _)| para.mark).collect()
}

#[test]
fn each_level_takes_its_mark_and_its_fonts_and_a_master_s_stand_over_the_document_s() {
    let plain = [words(&[0]), words(&[0])].concat();
    let document = read(
        &[style(
            kind::TX_MASTER_STYLE_9_ATOM,
            1,
            2,
            &[numbered(3, 1), numbered(4, 2)],
        )],
        &[style(
            kind::TX_MASTER_STYLE_10_ATOM,
            1,
            1,
            &[with_fonts(6, 7)],
        )],
    );
    let master = read(
        &[style(
            kind::TX_MASTER_STYLE_9_ATOM,
            1,
            3,
            &[plain, numbered(5, 9), numbered(6, 1)],
        )],
        &[],
    );
    let mut body = levels(3);
    document.add_to(1, &mut body);
    master.add_to(1, &mut body);
    assert_eq!(
        marks(&body),
        [
            Some(Mark::Number(3, 1)),
            Some(Mark::Number(5, 9)),
            Some(Mark::Number(6, 1))
        ]
    );
    let fonts: Vec<_> = body.levels.iter().map(|(_, c)| c.further).collect();
    let first = FurtherFonts {
        east_asian: Some(6),
        complex: Some(7),
    };
    assert_eq!(fonts, [Some(first), None, None]);
    // Another text type takes none of it.
    let mut title = levels(1);
    document.add_to(0, &mut title);
    assert_eq!(marks(&title), [None]);
}

#[test]
fn a_style_that_says_to_have_more_levels_than_it_holds_gives_those_it_holds() {
    for count in [2, 5, u16::MAX] {
        let styles = read(
            &[style(
                kind::TX_MASTER_STYLE_9_ATOM,
                0,
                count,
                &[numbered(3, 1)],
            )],
            &[],
        );
        let mut title = levels(5);
        styles.add_to(0, &mut title);
        assert_eq!(
            marks(&title),
            [Some(Mark::Number(3, 1)), None, None, None, None]
        );
    }
}

#[test]
fn what_the_document_states_beneath_every_style_stands_beneath_them() {
    let mark = [words(&[0]), words(&[0x0300_0000]), halves(&[1, 3, 4])].concat();
    let styles = read(
        &[atom(kind::TEXT_DEFAULTS_9_ATOM, &mark)],
        &[atom(kind::TEXT_DEFAULTS_10_ATOM, &with_fonts(1, 2))],
    );
    let (mut para, mut chars) = (Para::default(), Chars::default());
    styles.add_beneath(&mut para, &mut chars);
    assert_eq!(para.mark, Some(Mark::Number(3, 4)));
    assert_eq!(chars.further.and_then(|fonts| fonts.complex), Some(2));
}
