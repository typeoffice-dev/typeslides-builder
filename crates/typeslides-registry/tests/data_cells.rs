//! One cell of a `DataTable` stated by itself: what a call states of the cell writes, and what it
//! states to write another one, against the table the whole call expands to.

use std::collections::BTreeMap;

use typecore_registry::node::{Child, Node, Prop, object};
use typeslides_registry::data_table::{
    CellText, GridPlace, StatedCell, StatedPlace, TextAt, cell_key, state_cell,
};
use typeslides_registry::{PRESENTATION_COMPONENTS, Registry};

type Props = BTreeMap<String, Prop>;

fn s(text: &str) -> Prop {
    Prop::String(text.into())
}

fn props(p: Prop) -> Props {
    match p {
        Prop::Object(o) => o,
        other => panic!("no object: {other:?}"),
    }
}

/// A call of two columns with `rows` and `cells`.
fn call(rows: Vec<Vec<Prop>>, cells: Prop) -> Props {
    props(object([
        ("columns", Prop::List(vec![s("3cm"), s("3cm")])),
        (
            "rows",
            Prop::List(rows.into_iter().map(Prop::List).collect()),
        ),
        ("cells", cells),
    ]))
}

/// The table cell at (`row`, `column`) of the table the whole call `props` expands to.
fn expanded_cell(registry: &Registry, props: &Props, row: usize, column: usize) -> Props {
    let node = Node {
        props: props.clone(),
        ..Node::new("DataTable")
    };
    let frame = registry.normalized(&registry.expand(&node).expect("the call expands"));
    let list = |p: &Prop| match p {
        Prop::List(items) => items.clone(),
        one => vec![one.clone()],
    };
    let step = |p: &Prop, key: &str| match p {
        Prop::Object(o) => o
            .get(key)
            .cloned()
            .unwrap_or_else(|| panic!("{key}: {o:?}")),
        other => panic!("{key}: {other:?}"),
    };
    let table = ["graphicData", "tbl"]
        .iter()
        .fold(frame.props["graphic"].clone(), |p, k| step(&p, k));
    let tr = list(&step(&list(&table)[0], "tr"));
    props_of(&list(&step(&tr[row], "tc"))[column])
}

fn props_of(p: &Prop) -> Props {
    props(p.clone())
}

/// What the call states at (`row`, `column`).
fn stated(registry: &Registry, props: &Props, row: usize, column: usize) -> StatedCell {
    let grid = registry.data_grid(props).expect("a grid");
    registry
        .stated_cell(props, &grid, row, column)
        .expect("a cell")
}

/// The cell's words as one line a paragraph, `/` for a line break and `<..>` around a run with
/// props of its own.
fn words(registry: &Registry, cell: &Props) -> Vec<String> {
    let children = |n: &Node| -> String {
        n.children
            .iter()
            .map(|c| match c {
                Child::Text(t) => t.clone(),
                Child::Node(n) => panic!("a run holds text: {n:?}"),
            })
            .collect()
    };
    registry
        .cell_paragraphs(cell)
        .expect("words")
        .iter()
        .map(|p| {
            p.children
                .iter()
                .map(|c| match c {
                    Child::Text(t) => t.clone(),
                    Child::Node(n) if n.component == "Br" => "/".to_string(),
                    Child::Node(n) => {
                        let names: Vec<&str> = n.props.keys().map(String::as_str).collect();
                        format!("<{}:{}>", names.join(","), children(n))
                    }
                })
                .collect()
        })
        .collect()
}

/// `cell` with its words replaced by `paragraphs`.
fn rewritten(registry: &Registry, cell: &Props, paragraphs: &[Node]) -> Props {
    registry
        .cell_with_paragraphs(cell, paragraphs)
        .expect("the words are written")
}

fn paragraph(children: Vec<Child>) -> Node {
    Node {
        children: children.into(),
        ..Node::new("P")
    }
}

fn run(text: &str, look: Prop) -> Child {
    Child::from(Node {
        props: props(look),
        children: vec![Child::from(text)].into(),
        ..Node::new("R")
    })
}

#[test]
fn a_cell_writes_by_itself_what_the_whole_table_writes_there() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let call = call(
        vec![
            vec![object([
                ("text", s("Region")),
                ("colSpan", Prop::Number(2.0)),
                ("fill", s("#1B2A4A")),
            ])],
            vec![
                Prop::Number(12.0),
                object([
                    ("text", s("Up")),
                    ("rowSpan", Prop::Number(2.0)),
                    (
                        "border",
                        object([("width", s("1pt")), ("color", s("#000000"))]),
                    ),
                    ("props", object([("tcPr", object([("anchor", s("ctr"))]))])),
                ]),
            ],
            vec![Prop::Null],
        ],
        object([
            (
                "r2c1",
                object([(
                    "txBody",
                    object([("p", object([("r", object([("bold", Prop::Bool(true))]))]))]),
                )]),
            ),
            ("r1c2", object([("tcPr", object([("anchor", s("b"))]))])),
        ]),
    );
    let grid = registry.data_grid(&call).unwrap();
    assert_eq!(grid.size(), (3, 2));
    assert_eq!(
        grid.at(1, 1),
        Some(GridPlace::Cell {
            item: 1,
            rows: 2,
            columns: 1
        })
    );
    assert_eq!(grid.at(0, 1), Some(GridPlace::Covered { origin: (0, 0) }));
    assert_eq!(grid.origin(2, 1), Some((1, 1)));
    assert_eq!(grid.origin(2, 0), Some((2, 0)));
    assert_eq!(grid.at(3, 0), None);
    for row in 0..3 {
        for column in 0..2 {
            let cell = stated(&registry, &call, row, column);
            assert_eq!(
                registry.cell_written(&cell).unwrap(),
                expanded_cell(&registry, &call, row, column),
                "{}",
                cell_key(row, column)
            );
            // Stating a cell as it is changes nothing the call says of it.
            let again = registry
                .cell_stating(&cell.place, &registry.cell_written(&cell).unwrap())
                .unwrap();
            assert_eq!(again.place, cell.place, "{}", cell_key(row, column));
        }
    }
}

#[test]
fn words_of_one_run_are_the_items_text_and_others_stand_in_the_entry_of_cells() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let call = call(
        vec![vec![s("Q1"), Prop::Number(12.0)], vec![Prop::Null, s("")]],
        object([]),
    );
    let said = |row: usize, column: usize, paragraphs: &[Node]| {
        let cell = stated(&registry, &call, row, column);
        let written = registry.cell_written(&cell).unwrap();
        registry
            .cell_stating(&cell.place, &rewritten(&registry, &written, paragraphs))
            .unwrap()
    };
    let item = |p: Prop| StatedPlace::Item(p);
    // A text alone, as the kind of value it was where it still reads as one.
    let typed = said(0, 0, &[paragraph(vec!["Q2".into()])]);
    assert_eq!((typed.place, typed.residue), (item(s("Q2")), Props::new()));
    let typed = said(0, 1, &[paragraph(vec!["123".into()])]);
    assert_eq!(
        (typed.place, typed.residue),
        (item(Prop::Number(123.0)), Props::new())
    );
    let typed = said(0, 1, &[paragraph(vec!["12 %".into()])]);
    assert_eq!(
        (typed.place, typed.residue),
        (item(s("12 %")), Props::new())
    );
    let typed = said(1, 0, &[paragraph(vec!["x".into()])]);
    assert_eq!((typed.place, typed.residue), (item(s("x")), Props::new()));
    // Emptied, a cell is an empty text and keeps nothing else.
    let typed = said(0, 0, &[paragraph(Vec::new())]);
    assert_eq!((typed.place, typed.residue), (item(s("")), Props::new()));
    // A run's props are the entry's, over the item's text.
    let bold = said(
        0,
        0,
        &[paragraph(vec![run(
            "Q1",
            object([("bold", Prop::Bool(true))]),
        )])],
    );
    assert_eq!(bold.place, item(s("Q1")));
    assert_eq!(
        Prop::Object(bold.residue.clone()),
        object([(
            "txBody",
            object([(
                "p",
                object([("r", object([("rPr", object([("b", Prop::Bool(true))]))]))])
            )])
        )])
    );
    // Two paragraphs stand whole in the entry, under an empty text, and go back to the item's
    // text once they are one again.
    let two = said(
        0,
        0,
        &[paragraph(vec!["Q1".into()]), paragraph(vec!["net".into()])],
    );
    assert_eq!(two.place, item(s("")));
    let cell = registry.cell_written(&two).unwrap();
    assert_eq!(words(&registry, &cell), ["Q1", "net"]);
    let one = registry
        .cell_stating(
            &two.place,
            &rewritten(&registry, &cell, &[paragraph(vec!["Q1".into()])]),
        )
        .unwrap();
    assert_eq!((one.place, one.residue), (item(s("Q1")), Props::new()));
}

#[test]
fn paragraphs_read_of_a_cell_write_the_same_cell() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let rich = vec![
        Node {
            props: props(object([
                ("align", s("center")),
                ("spaceAfter", s("6pt")),
                ("level", Prop::Number(1.0)),
            ])),
            ..paragraph(vec![
                "a ".into(),
                run(
                    "b",
                    object([
                        ("bold", Prop::Bool(true)),
                        ("size", s("18pt")),
                        ("color", object([("scheme", s("accent1"))])),
                    ]),
                ),
                Child::from(Node::new("Br")),
                Child::from(Node {
                    props: props(object([
                        ("type", s("slidenum")),
                        ("id", s("{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}")),
                    ])),
                    children: vec![Child::from("3")].into(),
                    ..Node::new("Field")
                }),
                " c".into(),
            ])
        },
        paragraph(Vec::new()),
        paragraph(vec![run("d", object([("italic", Prop::Bool(true))]))]),
    ];
    let empty = registry
        .cell_written(&StatedCell {
            place: StatedPlace::Item(s("")),
            residue: Props::new(),
        })
        .unwrap();
    // A cell with no text holds one paragraph that states nothing.
    assert_eq!(
        registry.cell_paragraphs(&empty),
        Some(vec![paragraph(Vec::new())])
    );
    let cell = rewritten(&registry, &empty, &rich);
    assert_eq!(
        words(&registry, &cell),
        ["a <bold,color,size:b>/<id,type:3> c", "", "<italic:d>"]
    );
    let read = registry.cell_paragraphs(&cell).unwrap();
    assert_eq!(rewritten(&registry, &empty, &read), cell);
    // And the call that states it expands to it.
    let stated = registry
        .cell_stating(&StatedPlace::Item(s("")), &cell)
        .unwrap();
    let StatedPlace::Item(item) = stated.place else {
        panic!("a cell")
    };
    let call = call(
        vec![vec![s("x"), item]],
        Prop::Object(Props::from([(
            cell_key(0, 1),
            Prop::Object(stated.residue),
        )])),
    );
    assert_eq!(expanded_cell(&registry, &call, 0, 1), cell);
}

#[test]
fn a_fill_and_four_edges_alike_are_the_items_and_one_edge_is_the_entrys() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let line = |color: &str| object([("width", s("1pt")), ("color", s(color))]);
    let looks = |item: Prop| -> Props {
        let cell = StatedCell {
            place: StatedPlace::Item(item),
            residue: Props::new(),
        };
        registry.cell_written(&cell).unwrap()
    };
    let plain = StatedPlace::Item(s("Q1"));
    // The fill and the border of a cell that states them are what an item states.
    let framed = looks(object([
        ("text", s("Q1")),
        ("fill", s("#FFCC00")),
        ("border", line("#000000")),
    ]));
    let stated = registry.cell_stating(&plain, &framed).unwrap();
    assert_eq!(stated.residue, Props::new());
    let StatedPlace::Item(Prop::Object(item)) = &stated.place else {
        panic!("{stated:?}")
    };
    assert_eq!(
        item.keys().map(String::as_str).collect::<Vec<_>>(),
        ["border", "fill", "text"]
    );
    // One edge of another colour stays beside the border the item has.
    let mut one = framed.clone();
    let other = looks(object([("border", line("#FF0000"))]));
    let (Some(Prop::Object(pr)), Some(Prop::Object(of))) = (one.get_mut("tcPr"), other.get("tcPr"))
    else {
        panic!("cell properties")
    };
    pr.insert("lnB".into(), of["lnB"].clone());
    let edge = registry.cell_stating(&stated.place, &one).unwrap();
    assert_eq!(edge.place, stated.place);
    let Some(Prop::Object(pr)) = edge.residue.get("tcPr") else {
        panic!("{edge:?}")
    };
    assert_eq!(pr.keys().map(String::as_str).collect::<Vec<_>>(), ["lnB"]);
    // Both taken off, the item is its text again, still as a spec where it was written as one.
    let bare = registry
        .cell_stating(&stated.place, &looks(s("Q1")))
        .unwrap();
    assert_eq!(bare.place, StatedPlace::Item(object([("text", s("Q1"))])));
    assert_eq!(bare.residue, Props::new());
}

#[test]
fn a_cell_with_no_text_is_an_object_without_one_unless_the_call_stated_it() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let written = |item: Prop| {
        registry
            .cell_written(&StatedCell {
                place: StatedPlace::Item(item),
                residue: Props::new(),
            })
            .unwrap()
    };
    let two = |text: &str| written(object([("text", s(text)), ("colSpan", Prop::Number(2.0))]));
    let place = |item: Prop, wanted: &Props| {
        let stated = registry.cell_stating(&StatedPlace::Item(item), wanted);
        let stated = stated.expect("the cell is stated");
        assert_eq!(registry.cell_written(&stated).unwrap(), *wanted);
        stated.place
    };
    let spans = object([("colSpan", Prop::Number(2.0))]);
    let spelled = object([("text", s("")), ("colSpan", Prop::Number(2.0))]);
    assert_eq!(place(s("Q1"), &two("")), StatedPlace::Item(spans.clone()));
    assert_eq!(place(s(""), &two("")), StatedPlace::Item(spans));
    let full = object([("text", s("Q1")), ("colSpan", Prop::Number(2.0))]);
    assert_eq!(place(full, &two("")), StatedPlace::Item(spelled));
}

#[test]
fn props_an_item_states_stay_unless_nothing_takes_them_back() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let item = |look: Prop| {
        StatedPlace::Item(object([
            ("text", s("Q1")),
            (
                "props",
                object([
                    ("tcPr", object([("anchor", s("ctr"))])),
                    ("txBody", object([("p", object([("r", look)]))])),
                ]),
            ),
        ]))
    };
    let written = |place: &StatedPlace| {
        registry
            .cell_written(&StatedCell {
                place: place.clone(),
                residue: Props::new(),
            })
            .unwrap()
    };
    let plain = [paragraph(vec!["Q1".into()])];
    // Bold under its schema name: the entry takes it back and the item stays as written.
    let schema = item(object([("rPr", object([("b", Prop::Bool(true))]))]));
    let off = rewritten(&registry, &written(&schema), &plain);
    let stated = registry.cell_stating(&schema, &off).unwrap();
    assert_eq!(stated.place, schema);
    assert_eq!(registry.cell_written(&stated).unwrap(), off);
    // Bold as the convenience: no entry takes it back, so the item gives its props up.
    let convenience = item(object([("bold", Prop::Bool(true))]));
    let off = rewritten(&registry, &written(&convenience), &plain);
    let stated = registry.cell_stating(&convenience, &off).unwrap();
    assert_eq!(stated.place, StatedPlace::Item(object([("text", s("Q1"))])));
    assert_eq!(registry.cell_written(&stated).unwrap(), off);
}

#[test]
fn a_place_a_cell_spans_over_is_stated_by_its_entry_alone() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let place = StatedPlace::Covered {
        origin: (0, 0),
        row: 1,
        column: 1,
    };
    let bare = registry
        .cell_written(&StatedCell {
            place: place.clone(),
            residue: Props::new(),
        })
        .unwrap();
    assert_eq!(bare.get("hMerge"), Some(&Prop::Bool(true)));
    assert_eq!(bare.get("vMerge"), Some(&Prop::Bool(true)));
    let mut wanted = bare;
    wanted.insert("tcPr".into(), object([("anchor", s("ctr"))]));
    let stated = registry.cell_stating(&place, &wanted).unwrap();
    assert_eq!(stated.place, place);
    assert_eq!(
        Prop::Object(stated.residue.clone()),
        object([("tcPr", object([("anchor", s("ctr"))]))])
    );
    assert_eq!(registry.cell_written(&stated).unwrap(), wanted);
}

/// The name of a place a call states a part of a cell at.
fn place(at: &TextAt) -> String {
    match at {
        TextAt::Item => "item".to_string(),
        TextAt::Props(path) => format!("props.{}", path.join(".")),
        TextAt::Entry(path) => format!("cells.{}", path.join(".")),
    }
}

/// Where each run's text of the cell is stated, as `from:text@place`.
fn texts(registry: &Registry, cell: &StatedCell) -> Option<Vec<Vec<String>>> {
    let said = |t: &CellText| format!("{}:{}@{}", t.from, t.text, place(&t.at));
    Some(
        registry
            .cell_texts(cell)?
            .iter()
            .map(|p| p.texts.iter().map(said).collect())
            .collect(),
    )
}

#[test]
fn each_runs_text_is_told_where_the_call_states_it() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let cell = |item: Prop, residue: Prop| StatedCell {
        place: StatedPlace::Item(item),
        residue: props(residue),
    };
    let one = |text: &str| Some(vec![vec![text.to_string()]]);
    let said = |item: Prop, residue: Prop| texts(&registry, &cell(item, residue));
    let bold = || object([("rPr", object([("b", Prop::Bool(true))]))]);
    let p = |p: Prop| object([("txBody", object([("p", p)]))]);
    assert_eq!(said(s("Q1"), object([])), one("0:Q1@item"));
    assert_eq!(said(Prop::Number(12.0), object([])), one("0:12@item"));
    // Props of the run beside its text, from either side, leave the text the item's.
    assert_eq!(said(s("Q1"), p(object([("r", bold())]))), one("0:Q1@item"));
    let spec = |look: Prop| object([("text", s("Q1")), ("props", p(object([("r", look)])))]);
    assert_eq!(said(spec(bold()), object([])), one("0:Q1@item"));
    // A text the item's props or the entry state over it.
    assert_eq!(
        said(spec(object([("t", s("Q2"))])), object([])),
        one("0:Q2@props.txBody.p.r.t")
    );
    assert_eq!(
        said(
            spec(object([("t", s("Q2"))])),
            p(object([("r", object([("t", s("Q3"))]))]))
        ),
        one("0:Q3@cells.txBody.p.r.t")
    );
    // Paragraphs and runs the entry lists, line breaks and fields between them counted.
    let r = |t: &str| object([("t", s(t))]);
    let mixed = Prop::List(vec![
        object([("r", r("ab"))]),
        object([("br", object([]))]),
        object([("fld", object([("type", s("slidenum")), ("t", s("12"))]))]),
        object([("r", r("c"))]),
    ]);
    assert_eq!(
        said(
            s(""),
            p(Prop::List(vec![
                object([("r", Prop::List(vec![r("a"), r("bc")]))]),
                object([]),
                object([("choice", mixed)]),
            ]))
        ),
        Some(vec![
            vec![
                "0:a@cells.txBody.p.0.r.0.t".to_string(),
                "1:bc@cells.txBody.p.0.r.1.t".to_string(),
            ],
            vec![],
            vec![
                "0:ab@cells.txBody.p.2.choice.0.r.t".to_string(),
                "5:c@cells.txBody.p.2.choice.3.r.t".to_string(),
            ],
        ])
    );
    let paragraphs = |item: Prop, residue: Prop| -> Vec<String> {
        let cell = registry.cell_texts(&cell(item, residue)).unwrap();
        cell.iter().map(|p| place(&p.at)).collect()
    };
    assert_eq!(paragraphs(s("Q1"), object([])), ["item"]);
    assert_eq!(
        paragraphs(s(""), p(Prop::List(vec![object([]), object([])]))),
        ["cells.txBody.p.0", "cells.txBody.p.1"]
    );
    // An empty cell's text is the item's, unless its end mark gives a typed letter its look.
    assert_eq!(said(s(""), object([])), one("0:@item"));
    assert_eq!(said(Prop::Null, object([])), one("0:@item"));
    assert_eq!(
        said(s(""), p(object([("pPr", object([("algn", s("ctr"))]))]))),
        one("0:@item")
    );
    assert_eq!(
        said(
            s(""),
            p(object([(
                "endParaRPr",
                object([("sz", Prop::Number(2400.0))])
            )]))
        ),
        Some(vec![vec![]])
    );
}

#[test]
fn a_cell_goes_back_into_its_call() {
    let registry = Registry::new(&PRESENTATION_COMPONENTS);
    let mut call = call(
        vec![
            vec![object([
                ("text", s("Region")),
                ("colSpan", Prop::Number(2.0)),
            ])],
            vec![s("Q1"), s("12")],
        ],
        object([]),
    );
    call.remove("cells");
    let grid = registry.data_grid(&call).unwrap();
    let before = call.clone();
    let entry = |anchor: &str| props(object([("tcPr", object([("anchor", s(anchor))]))]));
    let put = |call: &mut Props, at: (usize, usize), place: StatedPlace, residue: Props| {
        state_cell(call, &grid, at, StatedCell { place, residue }).unwrap();
    };
    put(&mut call, (1, 1), StatedPlace::Item(s("13")), entry("ctr"));
    let covered = StatedPlace::Covered {
        origin: (0, 0),
        row: 0,
        column: 1,
    };
    put(&mut call, (0, 1), covered.clone(), entry("b"));
    assert_eq!(
        call["rows"],
        Prop::List(vec![
            match &before["rows"] {
                Prop::List(rows) => rows[0].clone(),
                other => panic!("{other:?}"),
            },
            Prop::List(vec![s("Q1"), s("13")]),
        ])
    );
    let Prop::Object(cells) = &call["cells"] else {
        panic!("{call:?}")
    };
    assert_eq!(cells.keys().collect::<Vec<_>>(), ["r1c2", "r2c2"]);
    // The last entry taken off takes `cells` with it.
    put(&mut call, (1, 1), StatedPlace::Item(s("12")), Props::new());
    put(&mut call, (0, 1), covered, Props::new());
    assert_eq!(call, before);
}
