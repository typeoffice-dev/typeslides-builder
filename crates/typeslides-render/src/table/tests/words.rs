//! A cell's words: drawn in its box, turned by its `vert`, wrapped
//! whatever it states, under the table style's text styles.

use typecore_draw::GlyphRun;

use super::*;

/// Every glyph run under the table with its map to the slide.
fn runs(drawn: &Rendered) -> Vec<(Affine, &GlyphRun)> {
    everything(drawn)
        .into_iter()
        .filter_map(|(at, i)| match i {
            Item::Glyphs(run) => Some((at, run)),
            _ => None,
        })
        .collect()
}

/// A table at (100, 50) px of one 200 by 96 px cell holding `body`, its
/// `a:tcPr` stating `pr` as attributes.
fn cell_of(pr: &str, body: &str) -> String {
    frame_at(
        (100, 50),
        &tbl(
            ">",
            &[200],
            &[(96, vec![tc("", &format!("{body}<a:tcPr {pr}/>"))])],
        ),
    )
}

/// A cell's words are drawn inside its box, at its top left inset by its
/// margins (0.1 in left, 0.05 in top).
#[test]
fn a_cells_words_are_drawn_in_its_box() {
    let drawn = render_text(cell_of("", &words("", "Hello")));
    let runs = runs(&drawn);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].1.text(), "Hello");
    let (map, run) = runs[0];
    let origin = run.origin();
    let at = map.apply(Point {
        x: origin.x + run.glyphs()[0].x,
        y: origin.y,
    });
    assert!((at.x - (100.0 + 9.6)).abs() < 0.5, "{at:?}");
    assert!(at.y > 50.0 + 4.8 && at.y < 50.0 + 96.0, "{at:?}");
}

/// The quarter turn of a run's map: positive for `vert`, negative for
/// `vert270`, none upright.
fn turn(drawn: &Rendered) -> f64 {
    let [_, b, ..] = runs(drawn)[0].0.matrix();
    b.round()
}

#[test]
fn a_cell_asking_for_turned_words_draws_them_turned() {
    let draw =
        |vert: &str| render_text(cell_of(&format!(r#"vert="{vert}""#), &words("", "Header3")));
    assert_eq!(turn(&draw("horz")), 0.0);
    assert_eq!(turn(&draw("vert")), 1.0);
    assert_eq!(turn(&draw("vert270")), -1.0);
    assert_eq!(turn(&draw("eaVert")), 1.0);
    assert_eq!(turn(&draw("mongolianVert")), 1.0);
    assert_eq!(
        turn(&draw("wordArtVert")),
        0.0,
        "a stacked cell is not turned"
    );
}

/// PowerPoint 16.113 breaks a long line in a cell stating `wrap="none"`
/// exactly where it breaks the same line in one stating `square`.
#[test]
fn a_cell_stating_no_wrap_wraps_as_one_stating_square() {
    let text = "one two three four five six seven eight nine ten eleven twelve";
    let draw = |wrap: &str| {
        let body = words("", text).replace("<a:bodyPr/>", &format!(r#"<a:bodyPr wrap="{wrap}"/>"#));
        render_text(cell_of("", &body))
    };
    let square = draw("square");
    assert!(runs(&square).len() > 1, "the words break in the cell");
    assert_eq!(square.list, draw("none").list);
}

/// A header cell holding `r_pr`'s run and a body cell under it, with the
/// style's `firstRow` part turning bold on.
fn header_and_body(r_pr: &str) -> Rendered {
    let style = inline_style(r#"<a:firstRow><a:tcTxStyle b="on"/><a:tcStyle/></a:firstRow>"#);
    render_text(frame_at(
        (0, 0),
        &tbl(
            &format!(r#"firstRow="1">{style}"#),
            &[200],
            &[
                (96, vec![tc("", &words(r_pr, "Header"))]),
                (96, vec![tc("", &words("", "Body"))]),
            ],
        ),
    ))
}

/// Whether the run of `text` is widened as a bold run in a regular face is.
fn widened(drawn: &Rendered, text: &str) -> bool {
    runs(drawn)
        .iter()
        .any(|(_, r)| r.text() == text && r.stroke.is_some())
}

/// The weight the style resolves has to reach a run that states none, which
/// fails in a way that looks like a deck that simply is not bold.
#[test]
fn the_first_rows_weight_reaches_a_run_that_states_none() {
    let drawn = header_and_body("");
    assert!(widened(&drawn, "Header"));
    assert!(
        !widened(&drawn, "Body"),
        "the part covers the first row alone"
    );
}

/// A run that states it is not bold keeps that: a header part may not
/// overrule a run's own refusal.
#[test]
fn a_header_run_that_states_it_is_not_bold_is_left_alone() {
    assert!(!widened(&header_and_body(r#"b="0""#), "Header"));
}
