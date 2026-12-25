//! What a page's drawing gives its shapes.

use super::{Sheet, read_sheet};
use crate::binary::escher::prop;
use crate::binary::record::{Record, kind};
use crate::binary::test_records::{Listed, container, record, words};
use crate::binary::xml::{Rels, shape_numbers, write_shapes};

/// The shape container of the shape `id` of type `ty`, with the records `more`.
fn shape(id: u32, ty: u16, flags: u32, more: &[Vec<u8>]) -> Vec<u8> {
    let own = record(2, ty, kind::FSP, &words(&[id, flags]));
    container(kind::SP_CONTAINER, &[&[own], more].concat())
}

/// An anchor on the page, in 576ths of an inch.
fn anchor([left, top, right, bottom]: [i16; 4]) -> Vec<u8> {
    let edges: Vec<u8> = [top, left, right, bottom]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    record(0, 0, kind::CLIENT_ANCHOR, &edges)
}

fn edges(kind: u16, values: [u32; 4]) -> Vec<u8> {
    record(0, 0, kind, &words(&values))
}

fn read(shapes: &[Vec<u8>], rules: &[[u32; 6]]) -> Sheet {
    let rules: Vec<Vec<u8>> = rules
        .iter()
        .map(|rule| record(1, 0, kind::CONNECTOR_RULE, &words(rule)))
        .collect();
    let patriarch = shape(1, 0, 5, &[]);
    let drawing = container(
        kind::DG_CONTAINER,
        &[
            container(kind::SPGR_CONTAINER, &[&[patriarch], shapes].concat()),
            container(kind::SOLVER_CONTAINER, &rules),
        ],
    );
    let slide = container(kind::SLIDE, &[container(kind::DRAWING, &[drawing])]);
    read_sheet(&Record::read(&slide).unwrap().0, &[])
}

/// PowerPoint 16.114 writes the places in a group as they stand in the file, whatever its units.
#[test]
fn the_shapes_of_a_group_keep_its_units() {
    let group = |table: bool| {
        let states = (prop::TABLE.to_le_bytes(), 1_u32.to_le_bytes());
        let states = record(3, 1, kind::FOPT, &[&states.0[..], &states.1].concat());
        let mut own = vec![
            edges(kind::FSPGR, [100, 200, 300, 260]),
            anchor([0, 0, 576, 288]),
        ];
        own.extend(table.then_some(states));
        let child = edges(kind::CHILD_ANCHOR, [100, 200, 200, 260]);
        container(
            kind::SPGR_CONTAINER,
            &[shape(2, 0, 0x201, &own), shape(3, 1, 0xA02, &[child])],
        )
    };
    let sheet = read(&[group(false), group(true)], &[]);
    let [shapes, table] = &sheet.shapes[..] else {
        panic!("{:?}", sheet.shapes);
    };
    assert_eq!(shapes.rect, [0, 0, 914_400, 457_200]);
    assert_eq!(shapes.child_space, Some([100, 200, 200, 60]));
    assert_eq!(shapes.children[0].rect, [100, 200, 100, 60]);
    // A table's are units of the slide.
    assert_eq!(table.child_space, Some([158_750, 317_500, 317_500, 95_250]));
    assert_eq!(table.children[0].rect, [158_750, 317_500, 158_750, 95_250]);
}

#[test]
fn a_connector_states_the_shapes_its_ends_are_attached_to() {
    let place = anchor([0, 0, 100, 100]);
    let page = [
        shape(4, 1, 0xA00, std::slice::from_ref(&place)),
        shape(5, 1, 0xA00, std::slice::from_ref(&place)),
        shape(6, 32, 0xB00, std::slice::from_ref(&place)),
        shape(7, 32, 0xB00, std::slice::from_ref(&place)),
    ];
    // The second connector ends at no site, and starts at a shape the page does not have.
    let sheet = read(&page, &[[1, 4, 5, 6, 3, 1], [2, 99, 5, 7, 0, 0xFFFF_FFFF]]);
    let listed = Listed::default();
    let mut out = String::new();
    let mut numbers = shape_numbers(&sheet.shapes);
    write_shapes(
        &mut out,
        &sheet.shapes,
        &listed.context(1 << 20),
        &mut Rels::default(),
        &mut numbers,
    );
    let connectors: Vec<&str> = out
        .split("<p:cNvCxnSpPr>")
        .skip(1)
        .filter_map(|rest| rest.split("</p:cNvCxnSpPr>").next())
        .collect();
    assert_eq!(
        connectors,
        [
            "<a:stCxn id=\"4\" idx=\"3\"/><a:endCxn id=\"5\" idx=\"1\"/>",
            ""
        ]
    );
}
