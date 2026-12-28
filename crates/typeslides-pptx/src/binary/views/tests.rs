use super::*;
use crate::binary::test_records::{atom, container, record};

/// `values` as the bytes of 32-bit numbers.
fn numbers(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|n| n.to_le_bytes()).collect()
}

/// A `ZoomViewInfoAtom` of the scale `n` to 100, begun at `origin`.
fn zoom(n: i32, origin: [i32; 2], fitted: u8) -> Vec<u8> {
    let mut data = numbers(&[n, 100, n, 100, 1, 2, 3, 4, 5, 6]);
    data.extend(numbers(&origin));
    data.extend([fitted, 0, 0, 0]);
    atom(kind::VIEW_INFO_ATOM, &data)
}

fn guide(way: i32, at: i32) -> Vec<u8> {
    record(0, 7, kind::GUIDE_ATOM, &numbers(&[way, at]))
}

/// The part of the views of the list that holds `views`, with the grid `grid`.
fn written(views: &[Vec<u8>], grid: Option<i32>) -> Option<String> {
    let list = container(kind::DOC_INFO_LIST, views);
    let tag = grid.map(|x| {
        let grid = atom(kind::GRID_SPACING_10_ATOM, &numbers(&[x, x]));
        atom(kind::BINARY_TAG_DATA_BLOB, &grid)
    });
    let tag = tag.as_deref().map(|tag| Record::read(tag).unwrap().0);
    let xml = views_xml(&Record::read(&list).unwrap().0, tag.as_ref(), 1)?;
    let (_, rest) = xml.split_once(NS).unwrap();
    Some(rest.to_string())
}

#[test]
fn each_view_is_written_as_it_was_left_and_notes_snap_as_slides_do() {
    let mut panes = numbers(&[-156_200_006, -1_000_000_000, 90, 100]);
    panes.extend([1, 2, 1, 2]);
    let views = [
        container(kind::NORMAL_VIEW, &[atom(kind::NORMAL_VIEW_ATOM, &panes)]),
        container(kind::NOTES_TEXT_VIEW, &[zoom(100, [0, 0], 0)]),
        record(
            0xF,
            1,
            kind::SLIDE_VIEW,
            &[
                atom(kind::SLIDE_VIEW_ATOM, &[0, 1, 0]),
                zoom(66, [-5, 7], 0),
            ]
            .concat(),
        ),
        container(
            kind::SLIDE_VIEW,
            &[
                atom(kind::SLIDE_VIEW_ATOM, &[0, 0, 1]),
                zoom(62, [-72, -156], 1),
                guide(0, 2448),
                guide(1, 3168),
            ],
        ),
        container(kind::OUTLINE_VIEW, &[zoom(33, [0, 0], 0)]),
        container(kind::SORTER_VIEW, &[zoom(50, [0, 0], 0)]),
    ];
    let scale =
        |n| format!("<p:scale><a:sx n=\"{n}\" d=\"100\"/><a:sy n=\"{n}\" d=\"100\"/></p:scale>");
    let plain = |n| {
        format!(
            "<p:cViewPr>{}<p:origin x=\"0\" y=\"0\"/></p:cViewPr>",
            scale(n)
        )
    };
    let expected = [
        "><p:normalViewPr horzBarState=\"maximized\" snapVertSplitter=\"1\" preferSingleView=\"1\"><p:restoredLeft sz=\"15620\"/><p:restoredTop sz=\"90000\"/></p:normalViewPr>".to_string(),
        format!("<p:slideViewPr><p:cSldViewPr snapToGrid=\"0\" snapToObjects=\"1\"><p:cViewPr varScale=\"1\">{}<p:origin x=\"-72\" y=\"-156\"/></p:cViewPr><p:guideLst><p:guide orient=\"horz\" pos=\"2448\"/><p:guide pos=\"3168\"/></p:guideLst></p:cSldViewPr></p:slideViewPr>", scale(62)),
        format!("<p:outlineViewPr>{}</p:outlineViewPr>", plain(33)),
        format!("<p:notesTextViewPr>{}</p:notesTextViewPr>", plain(100)),
        format!("<p:sorterViewPr>{}</p:sorterViewPr>", plain(50)),
        format!("<p:notesViewPr><p:cSldViewPr snapToGrid=\"0\" snapToObjects=\"1\"><p:cViewPr>{}<p:origin x=\"-5\" y=\"7\"/></p:cViewPr></p:cSldViewPr></p:notesViewPr>", scale(66)),
        "<p:gridSpacing cx=\"72008\" cy=\"72008\"/></p:viewPr>".to_string(),
    ]
    .concat();
    // Two millimetres.
    assert_eq!(written(&views, Some(0x5AB8 * 2)), Some(expected));
}

#[test]
fn a_view_that_states_no_scale_is_left_out() {
    assert_eq!(written(&[], None), None);
    let views = [
        container(kind::SLIDE_VIEW, &[zoom(0, [0, 0], 0)]),
        container(kind::OUTLINE_VIEW, &[]),
        container(
            kind::NORMAL_VIEW,
            &[atom(kind::NORMAL_VIEW_ATOM, &numbers(&[1, 0, 1, 1]))],
        ),
    ];
    assert_eq!(written(&views, None), None);
    let grid = "><p:gridSpacing cx=\"76200\" cy=\"76200\"/></p:viewPr>".to_string();
    assert_eq!(written(&views, Some(49_152)), Some(grid));
    // A view without a grid beside it has the grid of a new presentation.
    let sorter = [container(kind::SORTER_VIEW, &[zoom(50, [0, 0], 0)])];
    let xml = written(&sorter, None).unwrap();
    assert!(
        xml.ends_with("<p:gridSpacing cx=\"72008\" cy=\"72008\"/></p:viewPr>"),
        "{xml}"
    );
}

#[test]
fn a_view_has_a_bounded_number_of_guides() {
    let mut held = vec![zoom(100, [0, 0], 0)];
    held.extend((0..100).map(|at| guide(1, at)));
    let xml = written(&[container(kind::SLIDE_VIEW, &held)], None).unwrap();
    assert_eq!(xml.matches("<p:guide ").count(), GUIDES);
}

#[test]
fn the_print_settings_name_what_is_not_the_default() {
    let print = |data: &[u8]| {
        let atom = atom(kind::PRINT_OPTIONS_ATOM, data);
        print_xml(&Record::read(&atom).unwrap().0)
    };
    assert_eq!(print(&[0, 2, 0, 0, 0]), "<p:prnPr/>");
    assert_eq!(print(&[]), "<p:prnPr/>");
    assert_eq!(
        print(&[4, 1, 0, 1, 1]),
        "<p:prnPr prnWhat=\"handouts6\" clrMode=\"gray\" scaleToFitPaper=\"1\" frameSlides=\"1\"/>"
    );
    assert_eq!(
        print(&[6, 0, 0, 0, 0]),
        "<p:prnPr prnWhat=\"outline\" clrMode=\"bw\"/>"
    );
}
