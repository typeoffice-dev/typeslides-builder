//! Where cells are drawn: columns, rows grown to their words, spans,
//! merges and the right-to-left mirror.

use typecore_font::{MemoisingMeasurer, PairedTextMeasurer, ScriptFontContext, TextMeasurer};
use typecore_text::body::MeasureContext;
use typecore_text::math_measurer::equation_source;
use typecore_text::{EquationFace, MathMeasurer};
use typeslides_model::resolve::Scope;
use typeslides_text::applied::deck_kinsoku;
use typeslides_text::table::TableGrid;

use typeslides_model::schema::p;

use super::*;
use crate::table::table_of;

const LONG: &str =
    "a paragraph long enough that three short rows could not hold it between them at all";

/// The heights of the cells filled `hexes`, in that order.
fn heights(drawn: &Rendered, hexes: &[&str]) -> Vec<f64> {
    let fills = fills(drawn);
    hexes
        .iter()
        .map(|hex| {
            fills
                .iter()
                .find(|(c, _)| *c == colour(hex))
                .unwrap_or_else(|| panic!("no fill {hex}"))
                .1
                .height
        })
        .collect()
}

/// A one-column table of rows `h` px each, the first cell holding `first`
/// and every cell filled in its own grey.
fn column_of(first: &str, rows: usize, h: i64) -> String {
    let cells = (0..rows).map(|i| {
        let fill = tc_pr(&solid(&format!("{0}{0}{0}", 10 + i * 10)));
        if i == 0 {
            tc("", &format!("{first}{fill}"))
        } else {
            tc("", &fill)
        }
    });
    frame_at(
        (0, 0),
        &tbl(
            ">",
            &[200],
            &cells.map(|c| (h, vec![c])).collect::<Vec<_>>(),
        ),
    )
}

const GREYS: [&str; 3] = ["101010", "202020", "303030"];

/// `f` handed the grids of every table `slide` holds and one measure
/// context over the faces the tests draw in, as the layout measures them.
fn measured<R>(slide: String, f: impl FnOnce(&[TableGrid], &mut MeasureContext<'_>) -> R) -> R {
    let deck = Fixture {
        slide,
        ..Fixture::default()
    }
    .deck();
    let scope = Scope::slide(&deck, 0).expect("a scope");
    let tree = deck.slides[0]
        .slide
        .c_sld
        .as_deref()
        .and_then(|c| c.sp_tree.as_deref());
    let grids: Vec<TableGrid> = tree
        .map(|t| t.choice.as_slice())
        .unwrap_or_default()
        .iter()
        .filter_map(|choice| match choice {
            p::GroupShapeChoiceChoice::GraphicFrame(frame) => table_of(frame),
            _ => None,
        })
        .map(|table| TableGrid::new(&scope, table).expect("a grid"))
        .collect();
    let fonts = Fonts::new();
    let options = fonts.options();
    let text = options.text.expect("fonts");
    let script = ScriptFontContext::empty();
    let paired = PairedTextMeasurer::new(text.resolver, &script, text.mapping, text.platform);
    let resolver = text.resolver;
    let equations = EquationFace::new(move || equation_source(Some(resolver)));
    let math: Box<dyn TextMeasurer + '_> =
        Box::new(MathMeasurer::new(Box::new(paired), &equations));
    let mut ctx = MeasureContext::new(
        Box::new(MemoisingMeasurer::new(math)),
        deck_kinsoku(&deck.presentation),
    );
    f(&grids, &mut ctx)
}

/// The renderer draws the rows at the heights the layout measures and
/// writes (`typeslides_text::table`), for the same words and faces.
#[test]
fn the_rows_are_the_heights_the_layout_measures() {
    let slide = column_of(&words("", LONG), 3, 8)
        .replace(r#"<a:tc ><a:txBody>"#, r#"<a:tc rowSpan="2"><a:txBody>"#);
    let drawn = render_text(slide.clone());
    let size = measured(slide, |grids, ctx| grids[0].measure(ctx, None));
    let rows: Vec<f64> = size.rows.iter().map(|r| r / E as f64).collect();
    let drawn_rows = heights(&drawn, &GREYS);
    // The spanning cell covers the first two rows; the third is its own.
    assert!(
        (drawn_rows[0] - (rows[0] + rows[1])).abs() < 1e-9,
        "{drawn_rows:?} {rows:?}"
    );
    assert!(
        (drawn_rows[2] - rows[2]).abs() < 1e-9,
        "{drawn_rows:?} {rows:?}"
    );
    assert!(rows[1] > 8.0 + 1.0, "the span grew its last row: {rows:?}");
}

/// Each paragraph added to a cell grows its row by one line of the same
/// height.
#[test]
fn a_row_grows_by_the_drawn_line_height() {
    let height = |lines: usize| {
        let paragraph = r#"<a:p><a:r><a:rPr lang="en-US" sz="1000"><a:latin typeface="Calibri"/></a:rPr><a:t>first</a:t></a:r></a:p>"#;
        let body = format!(
            "<a:txBody><a:bodyPr/><a:lstStyle/>{}</a:txBody>",
            paragraph.repeat(lines)
        );
        heights(&render_text(column_of(&body, 1, 0)), &GREYS[..1])[0]
    };
    let (one, two, three) = (height(1), height(2), height(3));
    assert!(two > one);
    assert!(
        (three - two - (two - one)).abs() < 1e-9,
        "{one} {two} {three}"
    );
}

/// A row is as tall as its stated height or its words, whichever is more,
/// and with no fonts it keeps its stated height.
#[test]
fn a_row_is_its_stated_height_or_its_words() {
    let slide = column_of(&words("", LONG), 1, 8);
    let grown = heights(&render_text(slide.clone()), &GREYS[..1])[0];
    assert!(grown > 8.0 + 1.0, "{grown}");
    let unmeasured = render(slide);
    assert_eq!(heights(&unmeasured, &GREYS[..1])[0], 8.0);
    assert!(
        unmeasured
            .not_drawn
            .iter()
            .any(|n| n.what == "shape text (no fonts given to draw it in)")
    );
}

/// PowerPoint 16.113 keeps a row under a turned cell at its stated height
/// or the cell's top and bottom margins and 2 pt, whatever its words
/// (`testing/powerpoint-probes/table-vertical-cells`).
#[test]
fn a_turned_cell_asks_the_row_for_its_margins_and_two_points() {
    for vert in ["vert", "vert270"] {
        let slide = column_of(&words("", LONG), 1, 0)
            .replace("<a:tcPr>", &format!(r#"<a:tcPr vert="{vert}">"#));
        let row = heights(&render_text(slide), &GREYS[..1])[0];
        let want = (2.0 * 45_720.0 + 25_400.0) / E as f64;
        assert!((row - want).abs() < 1e-9, "{vert}: {row} against {want}");
    }
}

/// PowerPoint 16.113.4 for Mac never grows a row under a stacked cell: its words stand in
/// columns as tall as the cell (`testing/powerpoint-probes/vrt-variants`,
/// `wordart-vert-cells`), so the row asks for the cell's margins and 2 pt as a turned
/// cell's does.
#[test]
fn a_stacked_cell_never_grows_its_row() {
    for vert in ["wordArtVert", "wordArtVertRtl"] {
        let slide = column_of(&words("", LONG), 1, 0)
            .replace("<a:tcPr>", &format!(r#"<a:tcPr vert="{vert}">"#));
        let row = heights(&render_text(slide), &GREYS[..1])[0];
        let want = (2.0 * 45_720.0 + 25_400.0) / E as f64;
        assert!((row - want).abs() < 1e-9, "{vert}: {row} against {want}");
    }
}

/// A cell over three rows asks them together: the rows above keep their
/// own heights and the last takes the shortfall (`probes/table-rows.pptx`).
#[test]
fn a_spanning_cells_shortfall_grows_only_the_last_row_it_spans() {
    let rows = |first: &str, span: &str| {
        let cells: Vec<(i64, Vec<String>)> = (0..3)
            .map(|i| {
                let fill = tc_pr(&solid(GREYS[i]));
                let cell = match i {
                    0 => tc(span, &format!("{first}{fill}")),
                    _ => tc(r#"vMerge="1""#, &fill),
                };
                let side = tc("", &tc_pr(&solid(&format!("A{i}A{i}A{i}"))));
                (8, vec![cell, side])
            })
            .collect();
        let drawn = render_text(frame_at((0, 0), &tbl(">", &[200, 50], &cells)));
        heights(&drawn, &["A0A0A0", "A1A1A1", "A2A2A2"])
    };
    let bare = rows("", "");
    let grown = rows(&words("", LONG), r#"rowSpan="3""#);
    assert_eq!(grown[0], bare[0]);
    assert_eq!(grown[1], bare[1]);
    assert!(grown[2] > bare[2] + 1.0, "{grown:?} against {bare:?}");
}

/// Rows of 40, 0 and 40 px: in the first column a cell stands over the first two, in the second
/// one over the last two. The middle row has room for 2 pt and the larger of the margins at its
/// edges, the bottom one of the cell that ends in it or the top one of the cell that begins in it
/// (PowerPoint 16.114, measured in a file opened again).
#[test]
fn a_row_of_no_height_has_room_for_the_margins_of_the_cells_that_begin_or_end_in_it() {
    let middle = |margins: &str| {
        let own = format!("{}<a:tcPr {margins}/>", words("", "a"));
        let cell = |attrs: &str| tc(attrs, &own);
        let rows = [
            (60, vec![cell(r#"rowSpan="2""#), cell("")]),
            (0, vec![cell(r#"vMerge="1""#), cell(r#"rowSpan="2""#)]),
            (60, vec![cell(""), cell(r#"vMerge="1""#)]),
        ];
        let slide = frame_at((0, 0), &tbl(">", &[100, 100], &rows));
        let size = measured(slide, |grids, ctx| grids[0].measure(ctx, None));
        assert_eq!([size.rows[0], size.rows[2]], [60.0 * E as f64; 2]);
        size.rows[1]
    };
    let points = |pt: f64| pt * 12_700.0;
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1.0, "{a} against {b}");
    near(middle(""), points(3.6 + 2.0));
    near(middle(r#"marT="127000" marB="63500""#), points(10.0 + 2.0));
    near(middle(r#"marT="63500" marB="127000""#), points(10.0 + 2.0));
}

/// PowerPoint 16.113 keeps each row at its own height in a frame two and a
/// half times as tall: the frame's height does not stretch the rows.
#[test]
fn a_tall_frame_does_not_stretch_the_rows() {
    let slide = column_of("", 1, 96).replace(
        &format!(r#"<a:ext cx="{E}" cy="{E}"/>"#),
        &format!(r#"<a:ext cx="{}" cy="{}"/>"#, 200 * E, 240 * E),
    );
    assert_eq!(heights(&render_text(slide), &GREYS[..1])[0], 96.0);
}

/// A `gridSpan` cell is as wide as the columns it covers, and the `hMerge`
/// continuation after it draws no fill of its own.
#[test]
fn a_spanning_cell_covers_its_columns_and_its_continuation_draws_nothing() {
    let slide = frame_at(
        (0, 0),
        &tbl(
            ">",
            &[96, 96],
            &[(
                96,
                vec![
                    tc(r#"gridSpan="2""#, &tc_pr(&solid("0000FF"))),
                    tc(r#"hMerge="1""#, &tc_pr(&solid("FF0000"))),
                ],
            )],
        ),
    );
    let drawn = render(slide);
    let fills = fills(&drawn);
    assert_eq!(fills.len(), 1);
    assert_eq!(fills[0].0, colour("0000FF"));
    assert_eq!(fills[0].1.width, 192.0);
}

/// Three cells filled red, green and blue in columns of 96, 48 and 144 px.
fn three_columns(pr: &str, cells: [String; 3]) -> String {
    frame_at((0, 0), &tbl(pr, &[96, 48, 144], &[(96, cells.to_vec())]))
}

fn coloured(hex: &str, extra: &str) -> String {
    tc("", &tc_pr(&format!("{extra}{}", solid(hex))))
}

/// `a:tblPr @rtl` puts the first `a:gridCol` at the table's right edge:
/// the columns come out in the opposite order, each keeping its width.
#[test]
fn a_right_to_left_table_draws_its_first_column_at_the_right() {
    let cells = || {
        [
            coloured("FF0000", ""),
            coloured("00FF00", ""),
            coloured("0000FF", ""),
        ]
    };
    let ltr = render(three_columns(">", cells()));
    assert_eq!(filled_x(&ltr, "FF0000"), 0.0);
    assert_eq!(filled_x(&ltr, "00FF00"), 96.0);
    assert_eq!(filled_x(&ltr, "0000FF"), 144.0);
    let rtl = render(three_columns(r#"rtl="1">"#, cells()));
    assert_eq!(
        filled_x(&rtl, "FF0000"),
        192.0,
        "the first column, at the right"
    );
    assert_eq!(filled_x(&rtl, "00FF00"), 144.0);
    assert_eq!(
        filled_x(&rtl, "0000FF"),
        0.0,
        "the last column, at the left"
    );
}

/// A cell spanning two columns is mirrored as one block.
#[test]
fn a_span_in_a_right_to_left_table_is_mirrored_as_one_block() {
    let cells = || {
        [
            tc(r#"gridSpan="2""#, &tc_pr(&solid("FF0000"))),
            tc(r#"hMerge="1""#, ""),
            coloured("0000FF", ""),
        ]
    };
    let rtl = render(three_columns(r#"rtl="1">"#, cells()));
    assert_eq!(
        filled_x(&rtl, "FF0000"),
        144.0,
        "the 144-wide span, mirrored whole"
    );
    assert_eq!(filled_x(&rtl, "0000FF"), 0.0);
    let ltr = render(three_columns(">", cells()));
    assert_eq!(filled_x(&ltr, "FF0000"), 0.0);
    assert_eq!(filled_x(&ltr, "0000FF"), 144.0);
}

/// A table with no rows draws its group and nothing in it.
#[test]
fn a_table_with_no_rows_draws_an_empty_group() {
    let drawn = render(frame_at((0, 0), &tbl(">", &[], &[])));
    assert!(table_group(&drawn).items.is_empty());
}

/// The measure context a table is measured through is its memo of cell
/// heights (SlideGlance 1's `table/memo.rs`): measuring the table again K
/// times measures no cell again, and a table whose one cell's words
/// changed measures that cell alone.
#[test]
fn measuring_a_table_again_measures_only_the_cells_whose_words_changed() {
    let three = |first: &str| {
        let cells = ["one", "two", first].map(|w| tc("", &words("", w)));
        frame_at((0, 0), &tbl(">", &[200], &cells.map(|c| (8, vec![c]))))
    };
    let both = format!("{}{}", three("three"), three("changed"));
    measured(both, |grids, ctx| {
        let first = grids[0].measure(ctx, None);
        assert_eq!(
            (ctx.cached(), ctx.counts()),
            (3, (3, 0)),
            "one block a cell"
        );
        for _ in 0..32 {
            assert_eq!(grids[0].measure(ctx, None), first);
        }
        assert_eq!(
            (ctx.cached(), ctx.counts()),
            (3, (3, 96)),
            "measuring again lays nothing out and keeps nothing more"
        );
        grids[1].measure(ctx, None);
        assert_eq!(
            (ctx.cached(), ctx.counts()),
            (4, (4, 98)),
            "only the changed cell is laid out"
        );
    });
}
