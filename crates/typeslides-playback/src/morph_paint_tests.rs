//! What a morph draws under and over the outline of a pair, and the lines of the two, by the rules
//! measured on PowerPoint 16.114's movie of the `playback-morph-kinds` deck
//! (`testing/vrt/cases/playback-morph-kinds`).

use typecore_draw::{
    Clip, Coverage, Dash, EdgeMode, FillRule, Group, Item, Path, PathBuilder, PathItem, Rect,
    Stroke,
};

use crate::morph_picture_tests::{
    BLACK, BLUE, HALF, RED, WHITE, filled, halves, near, picture, row, slide, solid,
};

/// The box both elements of a pair rest in.
const AREA: Rect = Rect {
    x: 100.0,
    y: 20.0,
    width: 100.0,
    height: 60.0,
};

/// `item` as a part of an element that does not move: cut to its box.
fn aside(item: Item, area: Rect) -> Item {
    let mut g = Group::new(vec![item]);
    g.clip = Some(Clip {
        path: Path::rect(area).expect("a rectangle"),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    Item::Group(g)
}

/// The outline of the box, open along its left edge.
fn open() -> Path {
    let mut b = PathBuilder::new();
    b.move_to(AREA.x, AREA.y);
    b.line_to(AREA.x + AREA.width, AREA.y);
    b.line_to(AREA.x + AREA.width, AREA.y + AREA.height);
    b.line_to(AREA.x, AREA.y + AREA.height);
    b.finish().expect("an outline")
}

/// The outline of the box whose upper right corner stands `out` px further to the right.
fn leaning(out: f64) -> Path {
    let mut b = PathBuilder::new();
    b.move_to(AREA.x, AREA.y);
    b.line_to(AREA.x + AREA.width + out, AREA.y);
    b.line_to(AREA.x + AREA.width, AREA.y + AREA.height);
    b.line_to(AREA.x, AREA.y + AREA.height);
    b.close();
    b.finish().expect("an outline")
}

fn line(width: f64) -> Stroke {
    Stroke::new(solid(BLACK), width).expect("a line")
}

/// The row through the middle of the box half way between two slides that draw `a` and `b`.
fn between(a: Vec<Item>, b: Vec<Item>) -> Vec<[u8; 3]> {
    row_at(a, b, 50)
}

fn row_at(a: Vec<Item>, b: Vec<Item>, y: usize) -> Vec<[u8; 3]> {
    let (a, b) = (slide(WHITE, |_| a), slide(WHITE, |_| b));
    row((&a, AREA), (&b, AREA), HALF, y)
}

#[test]
fn what_lies_under_an_outline_or_a_picture_stays_under_it_and_what_lies_over_it_over() {
    let small = Rect::new(140.0, 20.0, 20.0, 60.0);
    let drawn = |ground: [u8; 3]| {
        vec![
            aside(filled(AREA, RED), AREA),
            filled(AREA, ground),
            aside(filled(small, BLUE), small),
        ]
    };
    let shapes = between(drawn(BLACK), drawn(BLACK));
    assert!(near(shapes[120], BLACK), "{:?}", shapes[120]);
    assert!(near(shapes[150], BLUE), "{:?}", shapes[150]);

    let pictured = slide(WHITE, |l| {
        vec![
            aside(filled(AREA, RED), AREA),
            picture(l, halves(BLACK, BLACK), AREA, None),
            aside(filled(small, BLUE), small),
        ]
    });
    let pictures = row((&pictured, AREA), (&pictured, AREA), HALF, 50);
    assert!(near(pictures[120], BLACK), "{:?}", pictures[120]);
    assert!(near(pictures[150], BLUE), "{:?}", pictures[150]);
}

#[test]
fn two_lines_of_an_outline_that_stays_are_mixed_each_as_it_is() {
    let grey = [128, 128, 128];
    let lined = |line: Option<Stroke>| {
        let mut item = filled(AREA, RED);
        if let Item::Path(p) = &mut item {
            p.stroke = line;
        }
        vec![item]
    };
    // 4 and 16 px over the edge at 100: 2 and 8 px beside it.
    let widths = between(lined(Some(line(4.0))), lined(Some(line(16.0))));
    assert!(near(widths[99], BLACK), "{:?}", widths[99]);
    assert!(near(widths[96], grey), "{:?}", widths[96]);
    assert!(near(widths[93], grey), "{:?}", widths[93]);
    // A line that comes has its width from the start.
    let comes = between(lined(None), lined(Some(line(8.0))));
    assert!(near(comes[96], grey), "{:?}", comes[96]);
    assert!(near(comes[95], WHITE), "{:?}", comes[95]);
    // Two lines of width 0, the thinnest there is, stay a pixel wide.
    let thin = || {
        let mut line = line(0.0);
        line.coverage = Coverage::Eighths;
        lined(Some(line))
    };
    let thinnest = between(thin(), thin());
    assert!(near(thinnest[99], grey), "{:?}", thinnest[99]);
    assert!(near(thinnest[98], WHITE), "{:?}", thinnest[98]);
    // Dashes of 10 px along the upper edge, mixed with the line that has none.
    let mut dashed = line(8.0);
    dashed.dash = Some(Dash::new(vec![10.0, 10.0], 0.0).expect("a dash"));
    let dashes = row_at(lined(Some(dashed)), lined(Some(line(8.0))), 18);
    assert!(near(dashes[125], BLACK), "{:?}", dashes[125]);
    assert!(near(dashes[135], grey), "{:?}", dashes[135]);
}

#[test]
fn an_outline_that_changes_has_one_line_of_the_width_between() {
    let drawn =
        |out: f64, width: f64| vec![Item::Path(PathItem::stroked(leaning(out), line(width)))];
    // The left edge stays where it is; the line of 10 px between the two reaches 5 px beside it.
    let row = between(drawn(0.0, 4.0), drawn(60.0, 16.0));
    assert!(near(row[96], BLACK), "{:?}", row[96]);
    assert!(near(row[93], WHITE), "{:?}", row[93]);
}

#[test]
fn an_open_outline_and_a_closed_one_are_mixed_with_the_line_between_theirs() {
    let (grey, light) = ([128, 128, 128], [191, 191, 191]);
    let bare = |path: Path| vec![Item::Path(PathItem::stroked(path, line(8.0)))];
    let closed = Path::rect(AREA).expect("a rectangle");
    // Two lines without a fill, one of them open along the left edge.
    let row = between(bare(open()), bare(closed));
    assert!(near(row[203], BLACK), "{:?}", row[203]);
    assert!(near(row[150], WHITE), "{:?}", row[150]);
    assert!(near(row[97], grey), "{:?}", row[97]);
    // A line without a fill and a fill without a line: 4 of its 8 px half way, black half clear.
    let row = between(bare(open()), vec![filled(AREA, RED)]);
    let back = between(vec![filled(AREA, RED)], bare(open()));
    for row in [row, back] {
        assert!(near(row[203], WHITE), "{:?}", row[203]);
        assert!(near(row[201], grey), "{:?}", row[201]);
        assert!(near(row[150], [255, 128, 128]), "{:?}", row[150]);
        assert!(near(row[99], light), "{:?}", row[99]);
    }
}
