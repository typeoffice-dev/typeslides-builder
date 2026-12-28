use super::*;
use crate::binary::record::{Record, kind};
use crate::binary::test_records::record;

fn stating(properties: &[(u16, u32)]) -> Props {
    let mut data = Vec::new();
    for (id, value) in properties {
        data.extend(id.to_le_bytes());
        data.extend(value.to_le_bytes());
    }
    let count = u16::try_from(properties.len()).unwrap();
    Props::read(
        &Record::read(&record(3, count, kind::FOPT, &data))
            .unwrap()
            .0,
    )
}

/// The property of the locks with `on` held and `off` stated not to hold.
fn protection(on: &[u32], off: &[u32]) -> Props {
    let bits = |bits: &[u32]| bits.iter().fold(0, |all, bit| all | 1 << bit);
    let stated = (bits(on) | bits(off)) << 16;
    stating(&[(prop::PROTECTION_BOOLEANS, stated | bits(on))])
}

#[test]
fn a_shape_states_the_locks_of_its_kind() {
    let all = protection(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], &[]);
    assert_eq!(
        locks_xml(&all, SHAPE, "spLocks", &[]),
        "<a:spLocks noGrp=\"1\" noSelect=\"1\" noRot=\"1\" noChangeAspect=\"1\" noMove=\"1\" noEditPoints=\"1\" noAdjustHandles=\"1\" noTextEdit=\"1\"/>"
    );
    assert_eq!(
        locks_xml(&all, GROUP, "grpSpLocks", &[]),
        "<a:grpSpLocks noGrp=\"1\" noUngrp=\"1\" noSelect=\"1\" noRot=\"1\" noChangeAspect=\"1\" noMove=\"1\"/>"
    );
    assert!(locks_xml(&all, PICTURE, "picLocks", &[]).contains(" noCrop=\"1\""));
    assert!(!locks_xml(&all, LINE, "cxnSpLocks", &[]).contains("noTextEdit"));
}

#[test]
fn a_lock_not_stated_is_the_one_its_kind_always_has() {
    let always = ["noChangeAspect"];
    let written = |props: &Props| locks_xml(props, PICTURE, "picLocks", &always);
    assert_eq!(written(&stating(&[])), "<a:picLocks noChangeAspect=\"1\"/>");
    assert_eq!(written(&protection(&[], &[7])), "");
    // A bit whose use is not stated says nothing.
    let unused = stating(&[(prop::PROTECTION_BOOLEANS, 1)]);
    assert_eq!(locks_xml(&unused, SHAPE, "spLocks", &[]), "");
}

#[test]
fn the_mode_of_both_ways_goes_before_the_modes_of_each() {
    let mode = |stated: &[(u16, u32)]| black_and_white(&stating(stated));
    assert_eq!(mode(&[]), None);
    assert_eq!(mode(&[(prop::BW_MODE, 1)]), Some("auto"));
    assert_eq!(
        mode(&[(prop::BW_MODE, 10), (prop::BW_MODE_GREY, 2)]),
        Some("hidden")
    );
    let each = [
        (prop::BW_MODE, 1),
        (prop::BW_MODE_GREY, 3),
        (prop::BW_MODE_PURE, 8),
    ];
    assert_eq!(mode(&each), Some("ltGray"));
    assert_eq!(mode(&[(prop::BW_MODE_PURE, 8)]), Some("black"));
    assert_eq!(mode(&[(prop::BW_MODE, 77)]), Some("auto"));
}

#[test]
fn the_mode_takes_the_place_of_the_one_the_properties_state() {
    assert_eq!(
        in_mode("<p:spPr/>", Some("gray")),
        "<p:spPr bwMode=\"gray\"/>"
    );
    assert_eq!(
        in_mode("<p:spPr bwMode=\"auto\"><a:noFill/></p:spPr>", Some("gray")),
        "<p:spPr bwMode=\"gray\"><a:noFill/></p:spPr>"
    );
    assert_eq!(
        in_mode("<p:spPr bwMode=\"auto\"/>", None),
        "<p:spPr bwMode=\"auto\"/>"
    );
}
