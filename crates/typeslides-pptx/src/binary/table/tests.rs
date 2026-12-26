//! The grid the shapes of a table give.

use std::cell::Cell;

use super::super::sheet::Shape;
use super::{LINE, Side, Table};

/// A shape of the type `shape_type` at `rect` (left, top, width, height).
fn shape(shape_type: u16, rect: [i64; 4]) -> Shape {
    Shape {
        spid: 1,
        shape_type,
        rect,
        ..Shape::default()
    }
}

fn group(children: Vec<Shape>) -> Shape {
    Shape {
        children,
        ..shape(0, [0, 0, 300, 100])
    }
}

/// Three columns and two rows, the first two cells of the upper row merged.
fn cells() -> Vec<Shape> {
    [
        [0, 0, 200, 40],
        [200, 0, 100, 40],
        [0, 40, 100, 60],
        [100, 40, 100, 60],
        [200, 40, 100, 60],
    ]
    .map(|rect| shape(1, rect))
    .to_vec()
}

#[test]
fn the_edges_of_the_cells_give_the_grid_and_a_wide_cell_spans_it() {
    let table = Table::of(&group(cells()), 100, &Cell::new(100)).expect("a table");
    assert_eq!(table.columns, [100, 100, 100]);
    assert_eq!(table.rows, [40, 60]);
    let spans: Vec<_> = table.places.iter().map(|p| (p.cell, p.span)).collect();
    assert_eq!(
        spans,
        [
            (0, (2, 1)),
            (0, (2, 1)),
            (1, (1, 1)),
            (2, (1, 1)),
            (3, (1, 1)),
            (4, (1, 1)),
        ]
    );
    assert!(table.places[1].after_column && !table.places[1].after_row);
}

#[test]
fn a_line_is_the_border_of_the_cells_on_both_its_sides() {
    let mut shapes = cells();
    // Under the upper row's last cell, and down the right edge of the whole table.
    shapes.push(shape(LINE, [200, 40, 100, 0]));
    shapes.push(shape(LINE, [300, 0, 0, 100]));
    // Across the last cell, from its bottom left corner.
    let mut up = shape(LINE, [200, 40, 100, 60]);
    up.flip_v = true;
    shapes.push(up);
    let table = Table::of(&group(shapes), 100, &Cell::new(100)).expect("a table");
    let border = |place: usize, side: Side| table.places[place].borders[side as usize];
    assert_eq!(border(2, Side::Bottom), Some(5));
    assert_eq!(border(5, Side::Top), Some(5));
    assert_eq!(border(2, Side::Right), Some(6));
    assert_eq!(border(5, Side::Right), Some(6));
    assert_eq!(border(5, Side::Up), Some(7));
    assert_eq!(border(5, Side::Down), None);
    assert_eq!(border(4, Side::Right), None);
}

#[test]
fn a_cell_over_several_places_takes_the_lines_of_its_far_edges() {
    let mut shapes = cells();
    // Down the right edge of the wide cell, and under it, a line for each column.
    shapes.push(shape(LINE, [200, 0, 0, 40]));
    shapes.push(shape(LINE, [0, 40, 100, 0]));
    shapes.push(shape(LINE, [100, 40, 100, 0]));
    let table = Table::of(&group(shapes), 100, &Cell::new(100)).expect("a table");
    assert_eq!(table.lines(0), [None, Some(5), None, Some(6), None, None]);
}

#[test]
fn shapes_that_overlap_or_leave_a_gap_are_no_table() {
    let mut twice = cells();
    twice.push(shape(1, [0, 0, 100, 40]));
    let table = |shapes| Table::of(&group(shapes), 100, &Cell::new(100));
    assert!(table(twice).is_none());
    let mut gap = cells();
    gap.pop();
    assert!(table(gap).is_none());
    assert!(table(Vec::new()).is_none());
}

#[test]
fn a_grid_of_more_places_than_the_part_can_hold_is_no_table() {
    // Each cell has edges of its own, so the grid grows with the square of the cells.
    let steps = (0..1000).map(|i| shape(1, [i, i, 1, 1])).collect();
    assert!(Table::of(&group(steps), 10_000, &Cell::new(usize::MAX)).is_none());
}

#[test]
fn borders_drawn_over_and_over_end_the_reading() {
    let mut shapes = cells();
    shapes.extend((0..1000).map(|_| shape(LINE, [0, 0, 300, 0])));
    assert!(Table::of(&group(shapes), 100, &Cell::new(100)).is_none());
}

/// A hundred cells on a diagonal, whose edges state a grid of ten thousand places.
fn diagonal() -> Vec<Shape> {
    (0..100).map(|i| shape(1, [i, i, 1, 1])).collect()
}

#[test]
fn a_grid_the_cells_cannot_fill_is_not_made() {
    let steps = Cell::new(10_000);
    assert!(Table::of(&group(diagonal()), 10_000, &steps).is_none());
    assert_eq!(steps.get(), 10_000);
}

#[test]
fn groups_that_are_no_table_draw_on_the_steps_of_all() {
    // A cell over every row but the last covers as many places as the others leave empty.
    let mut shapes = diagonal();
    shapes.push(shape(1, [0, 0, 100, 99]));
    let group_of_all = group(shapes);
    let steps = Cell::new(25_000);
    for left in [15_000, 5_000, 5_000] {
        assert!(Table::of(&group_of_all, 10_000, &steps).is_none());
        assert_eq!(steps.get(), left);
    }
    assert!(Table::of(&group(cells()), 10_000, &steps).is_some());
}
