//! Solids the camera turns, beside the same drawn four times as large. Where each plane of a solid
//! ends at the next one, no pixel between the two shows what lies behind them and none is covered
//! twice, so a pixel shows the mean of the sixteen it is drawn with there.

use super::{AT, Pixels, TURNED, frame, scene, shape, solid_fill};

/// How many levels a pixel may lie from that mean: two of the sixteen places a pixel is looked at
/// may fall on the other side of an edge between black and white.
const NEAR: f64 = 32.0;

#[test]
fn a_turned_bevel_of_one_colour_shows_no_rings_and_no_steps() {
    const TIMES: usize = 4;
    for geometry in ["ellipse", "roundRect", "rect"] {
        let element = shape(&format!(
            r#"{}{}{}<a:sp3d extrusionH="381000"><a:bevelT w="190500" h="95250"/></a:sp3d>"#,
            frame(AT, "", geometry),
            solid_fill("4472C4"),
            scene(TURNED),
        ));
        let one = Pixels::of(&element);
        let large = Pixels::scaled(&element, TIMES as f64);
        let mean = |x: usize, y: usize, c: usize| {
            let places = (0..TIMES * TIMES).map(|k| (x * TIMES + k % TIMES, y * TIMES + k / TIMES));
            let sum: u32 = places.map(|(x, y)| u32::from(large.at(x, y)[c])).sum();
            f64::from(sum) / (TIMES * TIMES) as f64
        };
        let [x0, y0, x1, y1] = one.extent();
        let away = |x: usize, y: usize| {
            let shown = one.at(x, y).map(f64::from);
            let apart = shown
                .iter()
                .enumerate()
                .map(|(c, shown)| (shown - mean(x, y, c)).abs());
            apart.fold(0.0, f64::max)
        };
        let far: Vec<_> = (y0..=y1)
            .flat_map(|y| (x0..=x1).map(move |x| (x, y)))
            .map(|(x, y)| (x, y, away(x, y)))
            .filter(|(.., by)| *by > NEAR)
            .collect();
        assert!(
            far.is_empty(),
            "{geometry}: {} {:?}",
            far.len(),
            &far[..far.len().min(8)]
        );
    }
}
