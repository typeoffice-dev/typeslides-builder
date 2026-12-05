//! Lines whose equation is larger than its text, reaches below it, or sets its top by a
//! limit, swept across sizes beside text at 20 pt.

use super::*;

pub(super) const SWEEP_XSUB1: [[u16; 3]; 35] = [
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 44, 68],
    [20, 45, 69],
    [20, 46, 70],
    [21, 47, 72],
    [21, 48, 73],
    [22, 49, 74],
    [22, 50, 75],
    [23, 51, 76],
    [23, 52, 78],
    [23, 53, 79],
    [24, 55, 80],
    [24, 56, 81],
    [25, 57, 82],
    [25, 58, 84],
    [26, 59, 85],
    [26, 60, 86],
    [27, 61, 87],
    [27, 62, 88],
    [28, 63, 90],
    [28, 64, 91],
    [29, 65, 92],
    [29, 66, 93],
];
pub(super) const SWEEP_SUMLOW: [[u16; 3]; 35] = [
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 44, 68],
    [20, 45, 69],
    [20, 46, 70],
    [21, 47, 72],
    [21, 48, 73],
    [22, 49, 74],
    [22, 50, 75],
    [23, 51, 76],
    [23, 52, 78],
    [23, 54, 79],
    [24, 55, 80],
    [24, 56, 81],
    [25, 57, 82],
    [25, 58, 84],
    [26, 59, 85],
    [26, 60, 86],
    [27, 61, 87],
    [27, 62, 88],
    [28, 63, 90],
    [28, 64, 91],
    [29, 65, 92],
    [29, 66, 93],
];

/// Calibri `H` at 20 pt and `x` sub 1, or a sum of `x` with only its lower
/// limit, at 14 to 31 pt: from about 20.5 pt the equation's run steps its
/// lines as text of its own size does, its single pitch and that size's
/// share below the baseline, although neither equation reaches as high as
/// the text. With the text's line alone 130 of these 210 baselines are a
/// point or more off; the one miss left is the sum at 25 pt, whose second
/// line PowerPoint drew at 54 where the boxes put it at 53.48.
pub(super) fn an_equation_larger_than_its_text_steps_its_line_as_text_of_its_size(
    bytes: &[u8],
) -> Result<(), Failed> {
    let face = equation_face(bytes);
    let m = &measurer(&face);
    let x_one = format!(
        "<m:sSub><m:e>{}</m:e><m:sub>{}</m:sub></m:sSub>",
        r("x"),
        r("1")
    );
    let sum_low = format!(
        "<m:nary><m:naryPr><m:chr m:val=\"\u{2211}\"/><m:supHide m:val=\"1\"/></m:naryPr>\
         <m:sub>{}</m:sub><m:sup/><m:e>{}</m:e></m:nary>",
        r("i"),
        r("x")
    );
    let mut misses = sweep_misses(m, &x_one, &SWEEP_XSUB1);
    misses.extend(sweep_misses(m, &sum_low, &SWEEP_SUMLOW));
    if misses.len() <= 1 {
        Ok(())
    } else {
        Err(format!(
            "{} baselines a point off:\n{}",
            misses.len(),
            misses.join("\n")
        )
        .into())
    }
}

pub(super) const SWEEP_SUBG: [[u16; 3]; 35] = [
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [18, 42, 67],
    [18, 42, 67],
    [18, 42, 67],
    [18, 42, 67],
    [18, 42, 67],
    [18, 43, 68],
    [19, 44, 69],
    [19, 45, 71],
    [19, 46, 72],
    [20, 47, 73],
    [20, 48, 75],
    [21, 49, 76],
    [21, 51, 77],
    [22, 52, 78],
    [22, 53, 80],
    [23, 54, 81],
    [23, 55, 82],
    [24, 56, 84],
    [24, 57, 85],
    [25, 58, 86],
    [25, 60, 88],
    [26, 61, 89],
    [26, 62, 90],
    [27, 63, 91],
    [27, 64, 93],
    [28, 65, 94],
    [28, 66, 95],
    [29, 67, 97],
    [29, 69, 98],
    [29, 70, 99],
];

/// Calibri `H` and `y` sub `g` or `y` sub `x` sub 1 twice and then `Hx`, at
/// 10 to 54 pt and at 50, 12.5, 17.5, 22.5 and 27.5 pt, and `y` sub `g` at
/// 14 to 31 pt beside `H` at 20 pt: the subscript reaches further below
/// the baseline than the text's share and sets the line's part below, and
/// the part above is the rest of the pitch but no less than
/// [`typecore_text::EQUATION_DEEP_LINE_ABOVE_EM`]. With the text's
/// 0.9391 above 44 of the 90 baselines at one size are a point high and
/// 52 of the sweep's 105 off; the two misses left are the sweep's first
/// and second lines at 16 pt, drawn at 19 and 43 where the boxes put them
/// at 18.44 and 42.44.
pub(super) fn a_line_whose_equation_reaches_below_the_text_takes_the_deep_share_above(
    bytes: &[u8],
) -> Result<(), Failed> {
    let face = equation_face(bytes);
    let m = &measurer(&face);
    let sub = |base: &str, script: &str| {
        format!("<m:sSub><m:e>{base}</m:e><m:sub>{script}</m:sub></m:sSub>")
    };
    let y_g = sub(&r("y"), &r("g"));
    let y_x_one = sub(&r("y"), &sub(&r("x"), &r("1")));
    type Lines = [(f64, [u16; 3]); 15];
    let drawn: [(&String, Lines); 2] = [
        (
            &y_g,
            [
                (10.0, [10, 22, 35]),
                (12.0, [11, 27, 42]),
                (14.0, [13, 31, 49]),
                (18.0, [17, 40, 64]),
                (20.0, [19, 45, 71]),
                (24.0, [23, 54, 85]),
                (28.0, [27, 63, 99]),
                (32.0, [30, 72, 113]),
                (40.0, [38, 90, 141]),
                (54.0, [51, 121, 191]),
                (50.0, [48, 112, 177]),
                (12.5, [12, 28, 44]),
                (17.5, [17, 39, 62]),
                (22.5, [21, 51, 79]),
                (27.5, [26, 62, 97]),
            ],
        ),
        (
            &y_x_one,
            [
                (10.0, [10, 23, 35]),
                (12.0, [11, 27, 43]),
                (14.0, [13, 32, 50]),
                (18.0, [17, 41, 64]),
                (20.0, [19, 45, 71]),
                (24.0, [23, 54, 85]),
                (28.0, [27, 63, 99]),
                (32.0, [30, 72, 113]),
                (40.0, [38, 90, 142]),
                (54.0, [51, 122, 191]),
                (50.0, [48, 113, 177]),
                (12.5, [12, 28, 44]),
                (17.5, [17, 39, 62]),
                (22.5, [21, 51, 80]),
                (27.5, [26, 62, 97]),
            ],
        ),
    ];
    let mut misses = Vec::new();
    for (body, points) in &drawn {
        for (size, theirs) in points {
            let ours = equation_line_baselines(m, body, *size);
            for (o, t) in ours.iter().zip(theirs) {
                if (o - f64::from(*t)).abs() > 1e-9 {
                    misses.push(format!("{body} at {size} pt: {ours:?}, drawn {theirs:?}"));
                }
            }
        }
    }
    misses.extend(sweep_misses(m, &y_g, &SWEEP_SUBG));
    if misses.len() <= 2 {
        Ok(())
    } else {
        Err(format!(
            "{} baselines a point off:\n{}",
            misses.len(),
            misses.join("\n")
        )
        .into())
    }
}

pub(super) const SWEEP_SUM: [[u16; 3]; 35] = [
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 43, 67],
    [19, 44, 68],
    [20, 45, 69],
    [20, 46, 71],
    [21, 47, 72],
    [21, 48, 73],
    [22, 49, 74],
    [22, 50, 75],
    [23, 52, 77],
    [23, 53, 78],
    [24, 54, 79],
    [24, 55, 80],
    [25, 56, 81],
    [25, 57, 83],
    [25, 58, 84],
    [26, 59, 85],
    [26, 60, 86],
    [27, 61, 87],
    [27, 62, 89],
    [28, 63, 90],
    [28, 64, 91],
    [29, 65, 92],
    [29, 67, 93],
];

/// Calibri `H` and an inline sum or product from `i` to `n` of `x` twice
/// and then `Hx`, at 10 to 54 pt (the product also at 50, 12.5, 17.5,
/// 22.5 and 27.5 pt), and the sum at 14 to 31 pt beside `H` at 20 pt: the
/// upper limit sets the equation's top, and its box reaches
/// `INLINE_UPPER_LIMIT_REACH_EM` above the limit's ink. At the ink 22 of
/// these 180 baselines are a point high; the two left are a point low, the
/// product's first line at 17.5 pt (16.51, drawn at 16) and the sum's
/// second at 30.5 pt beside 20 pt text (65.52, drawn at 65).
pub(super) fn a_line_whose_nary_limit_sets_its_top_takes_the_limits_reach(
    bytes: &[u8],
) -> Result<(), Failed> {
    let face = equation_face(bytes);
    let m = &measurer(&face);
    let nary_of = |sign: &str| {
        format!(
            "<m:nary><m:naryPr><m:chr m:val=\"{sign}\"/></m:naryPr>\
             <m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>",
            r("i"),
            r("n"),
            r("x")
        )
    };
    let sum = nary_of("\u{2211}");
    let product = nary_of("\u{220F}");
    let at_ten: [(f64, [u16; 3]); 10] = [
        (10.0, [9, 21, 33]),
        (12.0, [11, 26, 40]),
        (14.0, [13, 30, 47]),
        (18.0, [17, 39, 60]),
        (20.0, [19, 43, 67]),
        (24.0, [23, 52, 80]),
        (28.0, [26, 60, 94]),
        (32.0, [30, 69, 107]),
        (40.0, [38, 86, 134]),
        (54.0, [51, 116, 181]),
    ];
    let halves: [(f64, [u16; 3]); 5] = [
        (50.0, [47, 107, 167]),
        (12.5, [12, 27, 42]),
        (17.5, [16, 38, 59]),
        (22.5, [21, 48, 75]),
        (27.5, [26, 59, 92]),
    ];
    let mut misses = Vec::new();
    let lines = at_ten
        .iter()
        .map(|line| (&sum, line))
        .chain(at_ten.iter().chain(&halves).map(|line| (&product, line)));
    for (body, (size, theirs)) in lines {
        let ours = equation_line_baselines(m, body, *size);
        for (o, t) in ours.iter().zip(theirs) {
            if (o - f64::from(*t)).abs() > 1e-9 {
                misses.push(format!("{body} at {size} pt: {ours:?}, drawn {theirs:?}"));
            }
        }
    }
    misses.extend(sweep_misses(m, &sum, &SWEEP_SUM));
    if misses.len() <= 2 {
        Ok(())
    } else {
        Err(format!(
            "{} baselines a point off:\n{}",
            misses.len(),
            misses.join("\n")
        )
        .into())
    }
}
