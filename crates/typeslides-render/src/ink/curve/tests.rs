use super::*;

/// [`super::fit`]'s samples.
fn fit(points: &[(f64, f64, Option<f64>)], density: f64, max: usize) -> Option<Vec<Sample>> {
    super::fit(points, density, max).map(|f| f.samples)
}

/// [`super::fit`]'s steps, and its samples' number.
fn counted(points: &[(f64, f64, Option<f64>)], max: usize) -> (u64, usize) {
    let fit = super::fit(points, 1.0, max).expect("a fit");
    (fit.steps, fit.samples.len())
}

/// The zigzag `testing/powerpoint-probes/ink-brushes` draws with `fitToCurve` (`fit`), in the
/// part picture's pixels (130 per cm): seven points 260 px apart, 156 px up and down.
fn zigzag() -> Vec<(f64, f64, Option<f64>)> {
    (0..7)
        .map(|i| {
            (
                20.0 + 260.0 * i as f64,
                if i % 2 == 1 { 195.0 } else { 39.0 },
                None,
            )
        })
        .collect()
}

/// The y of the centre line PowerPoint drew for the zigzag, where the picture was read at x.
const POWERPOINT_CENTRE: [(f64, f64); 14] = [
    (100.0, 59.0),
    (300.0, 79.0),
    (500.0, 66.0),
    (700.0, 39.0),
    (900.0, 24.0),
    (1020.0, 32.0),
    (1100.0, 62.0),
    (1180.0, 108.0),
    (1260.0, 147.0),
    (1340.0, 171.0),
    (1380.0, 173.0),
    (1440.0, 158.0),
    (1500.0, 120.0),
    (1560.0, 62.0),
];

fn at_x(samples: &[Sample], x: f64) -> f64 {
    samples
        .iter()
        .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
        .expect("samples")
        .y
}

#[test]
fn the_zigzag_is_drawn_along_the_curve_powerpoint_drew() {
    let samples = fit(&zigzag(), 1.0, usize::MAX).expect("a curve");
    for (x, y) in POWERPOINT_CENTRE {
        let ours = at_x(&samples, x);
        assert!(
            (ours - y).abs() < 4.0,
            "at x {x}: PowerPoint {y}, fitted {ours}"
        );
    }
    // Not through the zigzag's lower vertices.
    assert!(at_x(&samples, 280.0) < 100.0);
}

#[test]
fn the_zigzag_is_cut_into_two_segments_at_the_fifth_point() {
    let stroke = Stroke::new(&zigzag(), 1.0).expect("stroke");
    let corners = stroke.corners().expect("corners");
    // No point turns sharply enough to be a corner.
    assert_eq!(corners, [0, 6]);
    let chain = stroke.chain(&corners).expect("a chain");
    assert_eq!(chain.knots.len(), 3);
    assert_eq!(chain.knots[1], stroke.u[4]);
    assert_eq!(chain.knots[2], stroke.u[6]);
    // The second segment's handles are built from the middle point alone: the first one is
    // the middle point itself for a middle point at half the span.
    let first = chain.ctrl[4];
    assert!((first.x - 1320.0).abs() < 1e-6 && (first.y - 195.0).abs() < 1e-6);
}

fn polyline(corner_after: usize, per_leg: usize) -> Vec<(f64, f64, Option<f64>)> {
    // An L: right along y = 100, then down along x = 100 + corner_after * 10.
    let mut points: Vec<(f64, f64, Option<f64>)> = (0..=corner_after)
        .map(|i| (100.0 + 10.0 * i as f64, 100.0, None))
        .collect();
    let x = 100.0 + 10.0 * corner_after as f64;
    points.extend((1..=per_leg).map(|j| (x, 100.0 + 10.0 * j as f64, None)));
    points
}

#[test]
fn a_right_angle_is_a_corner_and_stays_sharp() {
    let points = polyline(9, 9);
    let stroke = Stroke::new(&points, 1.0).expect("stroke");
    assert_eq!(stroke.corners().expect("corners"), [0, 9, 18]);
    let samples = fit(&points, 1.0, usize::MAX).expect("a curve");
    // The curve turns at the corner point itself.
    let corner = samples
        .iter()
        .min_by(|a, b| {
            let da = a.x * a.x + (a.y - 100.0) * (a.y - 100.0);
            let db = b.x * b.x + (b.y - 100.0) * (b.y - 100.0);
            da.total_cmp(&db)
        })
        .expect("samples");
    assert!(corner.y <= 100.0 + 1e-6);
    assert!(
        samples
            .iter()
            .any(|s| (s.x - 190.0).abs() < 1e-6 && (s.y - 100.0).abs() < 1e-6)
    );
}

#[test]
fn a_straight_stroke_is_drawn_straight_with_its_end_points() {
    let points: Vec<_> = (0..12).map(|i| (10.0 * i as f64, 20.0, None)).collect();
    let samples = fit(&points, 1.0, usize::MAX).expect("a curve");
    assert!(samples.iter().all(|s| (s.y - 20.0).abs() < 1e-6));
    assert_eq!(
        (samples[0].x, samples.last().expect("last").x),
        (0.0, 110.0)
    );
}

#[test]
fn repeats_and_a_lone_point_leave_nothing_to_fit() {
    assert!(fit(&[(5.0, 5.0, None); 4], 1.0, usize::MAX).is_none());
    assert!(fit(&[(5.0, 5.0, None)], 1.0, usize::MAX).is_none());
}

#[test]
fn the_pressure_is_carried_along_the_curve() {
    let points: Vec<_> = (0..8)
        .map(|i| (10.0 * i as f64, 20.0, Some(i as f64 / 7.0)))
        .collect();
    let samples = fit(&points, 1.0, usize::MAX).expect("a curve");
    assert_eq!(samples[0].pressure, Some(0.0));
    let end = samples.last().expect("last").pressure.expect("pressure");
    assert!((end - 1.0).abs() < 1e-9);
    assert!(samples.windows(2).all(|w| w[0].pressure <= w[1].pressure));
}

#[test]
fn two_points_are_a_line_and_three_a_curve_through_the_middle_point_alone() {
    let two = fit(&[(0.0, 0.0, None), (30.0, 0.0, None)], 1.0, usize::MAX).expect("a curve");
    assert!(two.iter().all(|s| s.y.abs() < 1e-9));
    let three = fit(
        &[(0.0, 0.0, None), (20.0, 20.0, None), (40.0, 0.0, None)],
        1.0,
        usize::MAX,
    )
    .expect("a curve");
    assert_eq!(three[0].y, 0.0);
    assert!(three.iter().any(|s| s.y > 5.0));
}

#[test]
fn hostile_numbers_leave_finite_samples() {
    let points = [
        (f64::NAN, 0.0, None),
        (0.0, 0.0, None),
        (1.0e300, 5.0, None),
        (-1.0e300, 9.0, Some(f64::NAN)),
        (3.0, 3.0, None),
    ];
    if let Some(samples) = fit(&points, 1.0, usize::MAX) {
        assert!(samples.iter().all(|s| s.x.is_finite() && s.y.is_finite()));
    }
}

/// The steps a stroke of `n` points may take.
fn allowed(n: usize) -> u64 {
    STEPS_PER_POINT * n as u64 + 4096
}

#[test]
fn a_stroke_wandering_in_a_small_box_takes_a_bounded_number_of_steps() {
    // Four thousand points going round a small loop: the corner window is as long as the stroke
    // and every point turns, so each step would scan the whole stroke.
    let lap = [
        (0.0, 0.0),
        (3.0, 1.0),
        (5.0, 4.0),
        (3.0, 7.0),
        (0.0, 7.0),
        (-2.0, 4.0),
        (-2.0, 1.0),
    ];
    let points: Vec<_> = (0..4_000)
        .map(|i| (lap[i % 7].0, lap[i % 7].1, None))
        .collect();
    let (steps, samples) = counted(&points, 100_000);
    assert!(steps <= allowed(4_000), "{steps} steps");
    assert!(samples <= 100_000 + 4_000);
}

#[test]
fn a_zigzag_of_sharp_turns_takes_a_bounded_number_of_steps() {
    // Points 40 apart across and 1 along: every point turns by nearly a half turn.
    let points: Vec<_> = (0..4_000)
        .map(|i| ((i % 2) as f64 * 40.0, (i / 2) as f64, None))
        .collect();
    let stroke = Stroke::new(&points, 1.0).expect("stroke");
    let corners = stroke.corners().expect("within the steps");
    assert!(corners.len() > 10, "{} corners", corners.len());
    assert!(
        stroke.steps.get() <= allowed(4_000),
        "{} steps",
        stroke.steps.get()
    );
    let (steps, _) = counted(&points, 100_000);
    assert!(steps <= allowed(4_000), "{steps} steps");
}

#[test]
fn a_long_straight_line_with_tiny_noise_takes_a_bounded_number_of_steps() {
    let points: Vec<_> = (0..4_000)
        .map(|i| (i as f64 * 3.0, 100.0 + (i % 3) as f64 * 0.4, None))
        .collect();
    let (steps, samples) = counted(&points, 100_000);
    assert!(steps <= allowed(4_000), "{steps} steps");
    assert!(samples > 0);
}

#[test]
fn a_stroke_past_the_point_limit_is_not_fitted() {
    let points: Vec<_> = (0..=MAX_FIT_POINTS)
        .map(|i| (i as f64, 0.0, None))
        .collect();
    assert!(super::fit(&points, 1.0, usize::MAX).is_none());
    assert!(super::fit(&points[..MAX_FIT_POINTS], 1.0, usize::MAX).is_some());
}

#[test]
fn a_stroke_of_one_repeated_point_takes_no_step() {
    assert!(super::fit(&[(5.0, 5.0, None); 4096], 1.0, usize::MAX).is_none());
}

#[test]
fn the_window_bounds_are_those_of_a_scan_along_the_chord_lengths() {
    // The binary search finds what a walk along the points finds, for windows of every size.
    let points: Vec<_> = (0..300)
        .map(|i| (i as f64 * 2.0 + (i % 7) as f64, (i % 11) as f64 * 3.0, None))
        .collect();
    let stroke = Stroke::new(&points, 1.0).expect("stroke");
    for tol in [1.0, 5.0, 30.0, 200.0, 1.0e9] {
        for prev in [0_i64, 7, 150] {
            for i in [0_i64, 1, 6, 7, 100, 149, 150, 298, 299, 300] {
                let walked = walk(&stroke, i, prev, tol);
                assert_eq!(
                    stroke.window(i, prev, tol),
                    walked,
                    "i {i} prev {prev} tol {tol}"
                );
            }
        }
    }
}

/// A window found one point at a time.
fn walk(stroke: &Stroke, i: i64, prev: i64, tol: f64) -> (bool, usize, usize) {
    let n = stroke.n();
    let ok = (0..n as i64).contains(&i);
    let at = if ok { i as usize } else { n - 1 };
    let mut hi = at + 1;
    let mut reaches = ok;
    loop {
        if hi >= n {
            hi = n - 1;
            reaches = false;
            break;
        }
        if stroke.u[hi] - stroke.u[at] >= tol || hi - at >= MAX_WINDOW_POINTS {
            break;
        }
        hi += 1;
    }
    let mut k = at as i64;
    loop {
        k -= 1;
        if k < prev
            || stroke.u[at] - stroke.u[k as usize] >= tol
            || at as i64 - k >= MAX_WINDOW_POINTS as i64
        {
            break;
        }
    }
    (reaches, max(k, 0) as usize, hi)
}

#[test]
fn the_samples_stay_within_the_budget_and_one_to_a_segment() {
    let points: Vec<_> = (0..400)
        .map(|i| {
            (
                i as f64 * 5.0,
                ((i % 63) as f64 - 31.0).abs() * 10.0 - 150.0 + (i % 5) as f64,
                None,
            )
        })
        .collect();
    let all = fit(&points, 1.0, usize::MAX).expect("a curve");
    let some = fit(&points, 1.0, 200).expect("a curve");
    assert!(
        some.len() < all.len() && some.len() <= 200 + 400,
        "{} {}",
        some.len(),
        all.len()
    );
    let one = fit(&points, 1.0, 1).expect("a curve");
    assert!(one.len() >= 2 && one.len() <= all.len());
}

#[test]
fn a_fit_that_would_pass_its_steps_is_given_up() {
    let points: Vec<_> = (0..200)
        .map(|i| (i as f64 * 3.0, ((i * 7) % 13) as f64 * 5.0, None))
        .collect();
    let mut stroke = Stroke::new(&points, 1.0).expect("stroke");
    assert!(stroke.corners().is_some());
    stroke.limit = 10;
    stroke.steps.set(0);
    assert!(stroke.corners().is_none() || stroke.chain(&[0, 199]).is_none());
    stroke.steps.set(0);
    assert!(stroke.chain(&[0, 199]).is_none());
}
