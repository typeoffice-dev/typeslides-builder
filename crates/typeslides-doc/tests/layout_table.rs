//! A table graphic frame laid out by its rows' text: a row grows to its words, a stated
//! row taller than them keeps its height, a cell over two columns wraps at both, a cell
//! over several rows grows only the last, and the frame is the grid.

use crate::common;

use std::collections::BTreeMap;

use common::{plain_levels, theme};
use typecore_doc::Built;
use typecore_model::schema::a;
use typecore_registry::{Node, Prop, object};
use typeslides_doc::{DeckModel, lay_out};
use typeslides_model::schema::p;
use typeslides_registry::PRESENTATION_COMPONENTS;
use typeslides_registry::{Registry, build_deck};

const TABLE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";
const LONG: &str = "Words enough to wrap onto several lines in a narrow column of a table";

fn s(v: &str) -> Prop {
    Prop::String(v.into())
}

fn cell(text: &str) -> Prop {
    object([
        (
            "txBody",
            object([
                ("bodyPr", Prop::Bool(true)),
                ("lstStyle", Prop::Bool(true)),
                ("p", object([("r", object([("t", s(text))]))])),
            ]),
        ),
        ("tcPr", Prop::Bool(true)),
    ])
}

fn with(cell: Prop, key: &str, value: Prop) -> Prop {
    let Prop::Object(mut map) = cell else {
        panic!("a cell is an object")
    };
    map.insert(key.to_owned(), value);
    Prop::Object(map)
}

fn row(height: &str, cells: Vec<Prop>) -> Prop {
    object([("h", s(height)), ("tc", Prop::List(cells))])
}

fn table(columns: &[&str], rows: Vec<Prop>) -> Node {
    let grid = columns.iter().map(|w| object([("w", s(w))])).collect();
    let tbl = object([
        ("tblPr", object([])),
        ("tblGrid", object([("gridCol", Prop::List(grid))])),
        ("tr", Prop::List(rows)),
    ]);
    Node::new("GraphicFrame")
        .keyed("t")
        .prop("flexShrink", Prop::Number(0.0))
        .prop(
            "graphic",
            object([("graphicData", object([("uri", s(TABLE_URI)), ("tbl", tbl)]))]),
        )
}

fn document_root(table: Node, master: Option<Node>) -> Node {
    let master = master.unwrap_or_else(|| Node::new("Master"));
    Node::new("Presentation")
        .child(
            master
                .prop("id", "m".into())
                .child(theme())
                .child(Node::new("Layout").prop("id", "l".into())),
        )
        .child(
            Node::new("Slide")
                .prop("layout", "l".into())
                .prop("alignItems", "start".into())
                .child(table),
        )
}

fn laid(table: Node, master: Option<Node>) -> Built {
    let root = document_root(table, master);
    let built = build_deck(
        &Registry::new(&PRESENTATION_COMPONENTS),
        &root,
        &BTreeMap::new(),
    )
    .unwrap_or_else(|f| panic!("{f:?}"));
    lay_out(built, &BTreeMap::new(), None).unwrap_or_else(|e| panic!("{e}"))
}

/// The written grid: column widths and row heights, in EMU.
fn grid(built: &Built) -> (Vec<i64>, Vec<i64>) {
    let deck_model = DeckModel::of(built);
    let tree = deck_model.deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .unwrap()
        .sp_tree
        .as_deref()
        .unwrap();
    let p::GroupShapeChoiceChoice::GraphicFrame(frame) = &tree.choice[0] else {
        panic!("a graphic frame")
    };
    let table = frame
        .graphic
        .as_deref()
        .unwrap()
        .graphic_data
        .as_deref()
        .unwrap()
        .content
        .iter()
        .find_map(|c| match c {
            a::GraphicalObjectDataContentChoice::Tbl(t) => Some(t),
            _ => None,
        })
        .unwrap();
    let columns = table
        .tbl_grid
        .as_deref()
        .unwrap()
        .grid_col
        .iter()
        .map(|c| c.w.unwrap().0)
        .collect();
    let rows = table.tr.iter().map(|r| r.h.unwrap().0).collect();
    (columns, rows)
}

fn frame(built: &Built) -> typecore_layout::Frame {
    let deck_model = DeckModel::of(built);
    deck_model.layout.parts[0].elements[0].frame
}

const CM: i64 = 360_000;

#[test]
fn a_short_row_grows_to_its_words_and_the_frame_is_the_grid() {
    let built = laid(
        table(
            &["3cm", "3cm"],
            vec![
                row("0.2cm", vec![cell(LONG), cell("x")]),
                row("1.5cm", vec![cell("a"), cell("b")]),
            ],
        ),
        None,
    );
    let (columns, rows) = grid(&built);
    assert_eq!(columns, vec![3 * CM, 3 * CM]);
    assert!(
        rows[0] > 2 * CM,
        "the first row grew to its words: {rows:?}"
    );
    assert_eq!(
        rows[1],
        3 * CM / 2,
        "a row taller than its words keeps its height"
    );
    let f = frame(&built);
    assert_eq!(f.cx, columns.iter().sum::<i64>());
    assert_eq!(f.cy, rows.iter().sum::<i64>());
}

#[test]
fn a_cell_over_two_columns_wraps_at_both() {
    let alone = grid(&laid(
        table(
            &["3cm", "3cm"],
            vec![row("0.2cm", vec![cell(LONG), cell("")])],
        ),
        None,
    ))
    .1[0];
    let spanning = grid(&laid(
        table(
            &["3cm", "3cm"],
            vec![row(
                "0.2cm",
                vec![
                    with(cell(LONG), "gridSpan", Prop::Number(2.0)),
                    with(cell(""), "hMerge", Prop::Bool(true)),
                ],
            )],
        ),
        None,
    ))
    .1[0];
    assert!(spanning < alone, "{spanning} against {alone}");
}

#[test]
fn a_cell_over_rows_grows_only_the_last_row_it_spans() {
    let rows_with = |first: Prop| {
        grid(&laid(
            table(
                &["3cm", "3cm"],
                vec![
                    row("0.5cm", vec![first, cell("a")]),
                    row(
                        "0.5cm",
                        vec![with(cell(""), "vMerge", Prop::Bool(true)), cell("b")],
                    ),
                    row(
                        "0.5cm",
                        vec![with(cell(""), "vMerge", Prop::Bool(true)), cell("c")],
                    ),
                ],
            ),
            None,
        ))
        .1
    };
    let bare = rows_with(with(cell("x"), "rowSpan", Prop::Number(3.0)));
    let grown = rows_with(with(cell(LONG), "rowSpan", Prop::Number(3.0)));
    assert_eq!(grown[0], bare[0]);
    assert_eq!(grown[1], bare[1]);
    assert!(grown[2] > bare[2], "{grown:?} against {bare:?}");
}

/// The cell text chain reaches the master's other style: a size it states makes the
/// same words take a taller row.
#[test]
fn a_cells_words_take_the_size_the_masters_other_style_states() {
    let rows = |master: Option<Node>| {
        grid(&laid(
            table(&["6cm"], vec![row("0.2cm", vec![cell("one line")])]),
            master,
        ))
        .1[0]
    };
    let large = Node::new("Master").prop(
        "txStyles",
        object([(
            "otherStyle",
            object([(
                "lvl1pPr",
                object([("defRPr", object([("sz", "40pt".into())]))]),
            )]),
        )]),
    );
    let plain = rows(None);
    let sized = rows(Some(large));
    assert!(sized > plain + CM / 2, "{sized} against {plain}");
}

/// A frame shorter than the rows its words need keeps every row at that need, and the
/// difference is reported as overflow; no row is written shorter to fit the frame.
#[test]
fn a_frame_shorter_than_its_rows_keeps_them_and_reports_the_overflow() {
    let rows = || {
        vec![
            row("0.2cm", vec![cell(LONG), cell("x")]),
            row("0.2cm", vec![cell(LONG), cell("y")]),
        ]
    };
    let free = laid(table(&["3cm", "3cm"], rows()), None);
    let held = laid(
        table(&["3cm", "3cm"], rows()).prop("height", s("1cm")),
        None,
    );
    let (_, free_rows) = grid(&free);
    let (_, held_rows) = grid(&held);
    assert_eq!(frame(&held).cy, CM);
    // Each row keeps what its words need; a free row may differ by the rounding EMU
    // the frame's last row absorbs.
    for (held, free) in held_rows.iter().zip(&free_rows) {
        assert!(
            (0..=1).contains(&(held - free)),
            "{held_rows:?} against {free_rows:?}"
        );
    }
    let held_model = DeckModel::of(&held);
    let info = &held_model.layout.parts[0].elements[0];
    assert_eq!(info.overflow, held_rows.iter().sum::<i64>() - CM);
    assert!(info.overflow > 0);
}

/// One `testing/powerpoint-probes/table-vertical-cells` case: a 3 cm table whose one
/// cell holds 18 pt Calibri, turned or not, with the margins and stated row height the
/// case names.
fn probe_table(vert: &str, margins: &str, row_cm100: i64) -> Node {
    let (top_bottom, sides) = match margins {
        "tb" => ("1cm", "0cm"),
        "lr" => ("0cm", "1cm"),
        _ => ("0cm", "0cm"),
    };
    let mut tc_pr = vec![
        ("marT", s(top_bottom)),
        ("marB", s(top_bottom)),
        ("marL", s(sides)),
        ("marR", s(sides)),
    ];
    if vert != "horz" {
        tc_pr.push(("vert", s(vert)));
    }
    let run = object([
        (
            "rPr",
            object([
                ("sz", s("18pt")),
                ("latin", object([("typeface", s("Calibri"))])),
            ]),
        ),
        ("t", s("Words turned in a cell")),
    ]);
    let cell = object([
        (
            "txBody",
            object([
                ("bodyPr", Prop::Bool(true)),
                ("lstStyle", Prop::Bool(true)),
                ("p", object([("r", run)])),
            ]),
        ),
        (
            "tcPr",
            Prop::Object(tc_pr.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()),
        ),
    ]);
    table(
        &["3cm"],
        vec![row(&format!("{}mm", row_cm100 as f64 / 10.0), vec![cell])],
    )
}

/// Every case of the vertical cell probe gets the row height PowerPoint gave it, to the
/// EMU, measured in the app fonts (Carlito for Calibri). As the master of the probe's deck, the
/// master states the other text style, which keeps the words of a cell whole.
#[test]
fn rows_take_the_heights_powerpoint_gave_turned_and_horizontal_cells() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/powerpoint-probes/table-vertical-cells/readings.tsv");
    let readings = std::fs::read_to_string(path).expect("the probe's readings are committed");
    let fonts = common::app_fonts();
    let master = Node::new("Master").prop("txStyles", object([("otherStyle", plain_levels())]));
    let mut differing = Vec::new();
    let mut cases = 0;
    for line in readings.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 4 {
            continue;
        }
        cases += 1;
        let row_cm100: i64 = f[2].parse().unwrap();
        let powerpoint = (f[3].parse::<f64>().unwrap() * 12_700.0).round() as i64;
        let built = lay_out(
            build_deck(
                &Registry::new(&PRESENTATION_COMPONENTS),
                &document_root(probe_table(f[0], f[1], row_cm100), Some(master.clone())),
                &BTreeMap::new(),
            )
            .unwrap_or_else(|e| panic!("{e:?}")),
            &BTreeMap::new(),
            Some(&fonts),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let ours = grid(&built).1[0];
        if (ours - powerpoint).abs() > 1 {
            differing.push(format!("{line}: {ours} EMU, PowerPoint {powerpoint}"));
        }
    }
    assert_eq!(cases, 24);
    assert!(differing.is_empty(), "{}", differing.join("\n"));
}
