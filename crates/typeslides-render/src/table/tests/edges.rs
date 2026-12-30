//! A cell's edges: its own, the table style's, the unstated black grid,
//! diagonals, compound lines and the right-to-left sides.

use super::*;

/// Two by two cells of 96 px under `pr`.
fn two_by_two(pr: &str, cell: impl Fn(usize, usize) -> String) -> String {
    let rows: Vec<(i64, Vec<String>)> = (0..2)
        .map(|r| (96, (0..2).map(|c| cell(r, c)).collect()))
        .collect();
    frame_at((0, 0), &tbl(pr, &[96, 96], &rows))
}

fn plain(_: usize, _: usize) -> String {
    tc("", "")
}

/// A whole-table part with `borders` inside `a:tcBdr`.
fn whole_table(borders: &str) -> String {
    inline_style(&format!(
        "<a:wholeTbl><a:tcStyle><a:tcBdr>{borders}</a:tcBdr></a:tcStyle></a:wholeTbl>"
    ))
}

/// A style edge `tag` stated as a 1 pt line in `hex`.
fn style_edge(tag: &str, hex: &str) -> String {
    format!("<a:{tag}>{}</a:{tag}>", line("ln", hex))
}

#[test]
fn a_cell_stating_its_four_sides_draws_one_segment_each() {
    let sides = ["lnL", "lnR", "lnT", "lnB"]
        .map(|t| line(t, "FF0000"))
        .concat();
    let drawn = render(frame_at(
        (0, 0),
        &tbl(">", &[96], &[(96, vec![tc("", &tc_pr(&sides))])]),
    ));
    assert_eq!(segments(&drawn).len(), 4);
    assert_eq!(stroked(&drawn, "FF0000").len(), 4);
}

/// PowerPoint 16.113 draws every edge of a table naming no style, or a
/// style nobody knows, as a solid black 1 pt line.
#[test]
fn a_table_with_no_style_draws_a_black_one_point_grid() {
    for pr in [
        ">".to_owned(),
        "><a:tableStyleId>{01234567-89AB-CDEF-0123-456789ABCDEF}</a:tableStyleId>".to_owned(),
    ] {
        let drawn = render(frame_at(
            (0, 0),
            &tbl(&pr, &[96], &[(96, vec![plain(0, 0)])]),
        ));
        let black = stroked(&drawn, "000000");
        assert_eq!(black.len(), 4, "{pr}");
        for s in black {
            assert!((s.width - 4.0 / 3.0).abs() < 1e-9, "{pr}: {s:?}");
        }
    }
}

/// A `dbl` edge is split into its two lines by the compound mask, as a
/// shape's `dbl` outline is; a single edge carries no mask.
#[test]
fn a_double_edge_is_split_by_the_compound_mask() {
    let double = r#"<a:lnT w="76200" cmpd="dbl"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:lnT>"#;
    let drawn = render(frame_at(
        (0, 0),
        &tbl(">", &[96], &[(96, vec![tc("", &tc_pr(double))])]),
    ));
    let masked: Vec<&Group> = everything(&drawn)
        .into_iter()
        .filter_map(|(_, i)| match i {
            Item::Group(g) if g.mask.is_some() => Some(g),
            _ => None,
        })
        .collect();
    assert_eq!(masked.len(), 1);
    let blue = stroked(&drawn, "0000FF");
    assert_eq!(blue.len(), 1);
    assert_eq!(
        (blue[0].from, blue[0].to),
        (Point { x: 0.0, y: 0.0 }, Point { x: 96.0, y: 0.0 })
    );
    assert_eq!(
        stroked(&drawn, "000000").len(),
        3,
        "the other sides are the grid's"
    );
}

/// PowerPoint 16.113 draws a style stating only `insideH` and `insideV` with
/// a black 1 pt frame: the outer edges do not take the inside colour.
#[test]
fn a_style_stating_only_its_inside_lines_is_framed_in_black() {
    let style = whole_table(&format!(
        "{}{}",
        style_edge("insideH", "B4C7E7"),
        style_edge("insideV", "B4C7E7")
    ));
    let drawn = render(two_by_two(&format!(">{style}"), plain));
    // Four cells, two outer and two inside sides each.
    assert_eq!(stroked(&drawn, "000000").len(), 8);
    assert_eq!(stroked(&drawn, "B4C7E7").len(), 8);
}

#[test]
fn an_edge_a_style_states_as_no_line_draws_nothing() {
    let none = |tag: &str| format!(r#"<a:{tag}><a:ln w="12700"><a:noFill/></a:ln></a:{tag}>"#);
    let style = whole_table(
        &["left", "right", "top", "bottom", "insideH", "insideV"]
            .map(none)
            .concat(),
    );
    let drawn = render(two_by_two(&format!(">{style}"), plain));
    assert!(segments(&drawn).is_empty());
}

/// A row part's bottom is each of its cells' bottom: Medium Style 2 draws
/// its rule under the header this way, where the whole table's inside line
/// would otherwise stand.
#[test]
fn the_header_rule_is_the_first_row_parts_bottom() {
    let style = inline_style(&format!(
        "<a:wholeTbl><a:tcStyle><a:tcBdr>{}</a:tcBdr></a:tcStyle></a:wholeTbl><a:firstRow><a:tcStyle><a:tcBdr>{}</a:tcBdr></a:tcStyle></a:firstRow>",
        style_edge("insideH", "AAAAAA"),
        style_edge("bottom", "FFFFFF"),
    ));
    let drawn = render(two_by_two(&format!(r#"firstRow="1">{style}"#), plain));
    assert_eq!(stroked(&drawn, "FFFFFF").len(), 2);
    assert_eq!(stroked(&drawn, "AAAAAA").len(), 2);
}

/// A diagonal is drawn only where the cell or a style part states one.
#[test]
fn diagonal_edges_are_drawn_corner_to_corner() {
    let diagonals = format!(
        "{}{}",
        line("lnTlToBr", "FF0000"),
        line("lnBlToTr", "00FF00")
    );
    let drawn = render(frame_at(
        (0, 0),
        &tbl(">", &[96], &[(96, vec![tc("", &tc_pr(&diagonals))])]),
    ));
    // The two diagonals and the four sides of the unstated grid.
    assert_eq!(segments(&drawn).len(), 6);
    let down = stroked(&drawn, "FF0000");
    assert_eq!(
        (down[0].from, down[0].to),
        (Point { x: 0.0, y: 0.0 }, Point { x: 96.0, y: 96.0 })
    );
    let up = stroked(&drawn, "00FF00");
    assert_eq!(
        (up[0].from, up[0].to),
        (Point { x: 0.0, y: 96.0 }, Point { x: 96.0, y: 0.0 })
    );
}

/// `probes/table-diagonals.pptx` slide 3: PowerPoint draws the `wholeTbl`
/// `tl2br` in every cell and a cell's own `lnTlToBr` in its place.
#[test]
fn a_style_diagonal_is_drawn_and_a_cells_own_diagonal_wins() {
    let style = whole_table(&style_edge("tl2br", "FF0000"));
    let drawn = render(two_by_two(&format!(">{style}"), |r, c| {
        if (r, c) == (1, 0) {
            tc("", &tc_pr(&line("lnTlToBr", "00B050")))
        } else {
            plain(r, c)
        }
    }));
    assert_eq!(stroked(&drawn, "FF0000").len(), 3);
    assert_eq!(stroked(&drawn, "00B050").len(), 1);
}

/// A cell's own edge that states no fill at all is stroked in opaque black
/// (`SlideGlance/slideglance:testing/corpus/decks/probes/table-rtl.pptx`), and one stating
/// `a:noFill` draws nothing over the grid it replaces.
#[test]
fn an_own_edge_stating_no_fill_is_black_and_a_no_fill_edge_draws_nothing() {
    let sides = r#"<a:lnL w="38100"/><a:lnR w="12700"><a:noFill/></a:lnR>"#;
    let drawn = render(frame_at(
        (0, 0),
        &tbl(">", &[96], &[(96, vec![tc("", &tc_pr(sides))])]),
    ));
    let black = stroked(&drawn, "000000");
    // The left side 3 pt, the top and bottom of the grid; no right side.
    assert_eq!(black.len(), 3);
    assert!(
        black
            .iter()
            .any(|s| (s.width - 4.0).abs() < 1e-9 && s.from.x == 0.0)
    );
    assert!(black.iter().all(|s| !(s.from.x == 96.0 && s.to.x == 96.0)));
}

/// A rule is as wide as it states, so one of width 0 is none, whatever fill it states or leaves
/// out (`testing/powerpoint-probes/text-outline-width`).
#[test]
fn an_edge_of_width_0_draws_nothing() {
    let red = r#"<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>"#;
    let thin = format!(r#"<a:lnL w="1">{red}</a:lnL><a:lnR w="0">{red}</a:lnR><a:lnT w="0"/>"#);
    let drawn = render(frame_at(
        (0, 0),
        &tbl(">", &[96], &[(96, vec![tc("", &tc_pr(&thin))])]),
    ));
    let sides = stroked(&drawn, "FF0000");
    assert_eq!(sides.len(), 1, "the left side");
    assert!(sides[0].width < 0.001 && sides[0].from.x == 0.0);
    // The bottom of the grid; no top.
    assert_eq!(stroked(&drawn, "000000").len(), 1);
}

/// A style edge naming a theme line (`a:lnRef`) is that line in the
/// reference's colour.
#[test]
fn a_style_edge_by_reference_is_the_theme_line_in_its_colour() {
    let style =
        whole_table(r#"<a:top><a:lnRef idx="1"><a:srgbClr val="C00000"/></a:lnRef></a:top>"#);
    let slide = frame_at(
        (0, 0),
        &tbl(&format!(">{style}"), &[96], &[(96, vec![plain(0, 0)])]),
    );
    let drawn = render_slide(
        &Fixture {
            slide,
            fmt_scheme: Some(
                r#"<a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w="25400"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>"#
                    .to_owned(),
            ),
            ..Fixture::default()
        }
        .deck(),
        0,
        &RenderOptions::default(),
    )
    .expect("a slide");
    let red = stroked(&drawn, "C00000");
    assert_eq!(red.len(), 1);
    assert!((red[0].width - 25_400.0 / E as f64).abs() < 1e-9);
}

/// Three cells of 96, 48 and 144 px; cell `i` has `lnL` `LEFTS[i]` and
/// `lnR` `RIGHTS[i]`.
const LEFTS: [&str; 3] = ["FF0000", "0000FF", "FFC000"];
const RIGHTS: [&str; 3] = ["00B050", "FF00FF", "00B0F0"];

fn bordered(pr: &str) -> String {
    let cells: Vec<String> = (0..3)
        .map(|i| {
            tc(
                "",
                &tc_pr(&format!(
                    "{}{}",
                    line("lnL", LEFTS[i]),
                    line("lnR", RIGHTS[i])
                )),
            )
        })
        .collect();
    frame_at((0, 0), &tbl(pr, &[96, 48, 144], &[(96, cells)]))
}

/// The x of the segment stroked `hex` and its place in drawing order.
fn side(drawn: &Rendered, hex: &str) -> (f64, usize) {
    let all = segments(drawn);
    let at = all
        .iter()
        .position(|s| s.colour == colour(hex))
        .unwrap_or_else(|| panic!("no segment {hex}"));
    (all[at].from.x, at)
}

/// `lnL` is the edge a cell's reading starts at, so in a right-to-left
/// table it is drawn on the cell's right; on an edge two cells share, the
/// earlier cell's `lnR` is painted over the later cell's `lnL`, in either
/// direction (`SlideGlance/slideglance:testing/corpus/decks/probes/table-rtl.pptx`).
#[test]
fn a_right_to_left_cell_starts_its_sides_at_its_right() {
    let ltr = render(bordered(">"));
    assert_eq!(side(&ltr, LEFTS[0]).0, 0.0);
    assert_eq!(side(&ltr, RIGHTS[0]).0, 96.0);
    assert_eq!(side(&ltr, RIGHTS[2]).0, 288.0);
    let rtl = render(bordered(r#"rtl="1">"#));
    assert_eq!(
        side(&rtl, LEFTS[0]).0,
        288.0,
        "the first lnL, at the table's right"
    );
    assert_eq!(side(&rtl, RIGHTS[0]).0, 192.0);
    assert_eq!(
        side(&rtl, LEFTS[1]).0,
        192.0,
        "shares the edge with the first lnR"
    );
    assert_eq!(
        side(&rtl, RIGHTS[2]).0,
        0.0,
        "the last lnR, at the table's left"
    );
    for drawn in [&ltr, &rtl] {
        for i in 0..2 {
            assert!(
                side(drawn, RIGHTS[i]).1 > side(drawn, LEFTS[i + 1]).1,
                "cell {i}'s lnR is painted over cell {}'s lnL",
                i + 1
            );
        }
    }
}

/// A `vMerge` continuation draws its own side edges, which the cell above
/// may not reach far enough to; its top and bottom are the span's.
#[test]
fn a_vertical_continuation_draws_its_own_sides() {
    let cells = vec![
        (96, vec![tc(r#"rowSpan="2""#, "")]),
        (
            96,
            vec![tc(
                r#"vMerge="1""#,
                &tc_pr(&format!(
                    "{}{}{}",
                    line("lnL", "FF0000"),
                    line("lnR", "00FF00"),
                    line("lnT", "0000FF")
                )),
            )],
        ),
    ];
    let drawn = render(frame_at((0, 0), &tbl(">", &[96], &cells)));
    let left = stroked(&drawn, "FF0000");
    assert_eq!(
        (left[0].from, left[0].to),
        (Point { x: 0.0, y: 96.0 }, Point { x: 0.0, y: 192.0 })
    );
    assert_eq!(stroked(&drawn, "00FF00").len(), 1);
    assert!(stroked(&drawn, "0000FF").is_empty());
}
