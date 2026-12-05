//! Lines whose equation's script, fraction, matrix or radical sets their top.

use super::*;

/// The same boxes for `b` squared, `b` to the `x` squared and `b` to the
/// `x` to the 2 squared, at 10 to 54 pt and at 50, 12.5, 17.5, 22.5 and
/// 27.5 pt: PowerPoint's three baselines in whole points below the block's
/// top, and `b` squared at 14 to 31 pt beside `H` at 20 pt. PowerPoint
/// leaves about 0.112 em above a script that sets the top, not the 0.144
/// above a fraction: at 0.144 103 of the 120 at one size are a point or two
/// low. `b` squared passes the text's part above by less than
/// [`typecore_text::EQUATION_SET_LINE_MARGIN_EM`], so its lines keep the
/// text's share below; with the smaller share 20 of these 225 baselines
/// are a point off, and with the text's 7 are, none by more.
pub(super) fn a_line_whose_script_sets_its_top_keeps_the_scripts_room(
    bytes: &[u8],
) -> Result<(), Failed> {
    let face = equation_face(bytes);
    let m = &measurer(&face);
    let two = r("2");
    let x_two = sup(&r("x"), &r("2"));
    let x_two_two = sup(&r("x"), &sup(&r("2"), &r("2")));
    // Each size with its three baselines.
    type Lines = Vec<(f64, [u16; 3])>;
    let drawn: [(String, Lines); 3] = [
        (
            sup(&r("b"), &two),
            vec![
                (10.0, [9, 21, 33]),
                (12.0, [11, 26, 40]),
                (14.0, [13, 30, 47]),
                (18.0, [17, 39, 60]),
                (20.0, [19, 43, 67]),
                (24.0, [23, 51, 80]),
                (28.0, [26, 60, 93]),
                (32.0, [30, 69, 107]),
                (40.0, [38, 86, 133]),
                (54.0, [51, 116, 180]),
            ],
        ),
        (
            sup(&r("b"), &x_two),
            vec![
                (10.0, [11, 25, 37]),
                (12.0, [13, 30, 44]),
                (14.0, [16, 35, 51]),
                (18.0, [20, 44, 66]),
                (20.0, [22, 49, 73]),
                (24.0, [27, 59, 88]),
                (28.0, [31, 69, 103]),
                (32.0, [35, 79, 117]),
                (40.0, [44, 99, 147]),
                (54.0, [60, 134, 198]),
                (50.0, [55, 124, 183]),
                (12.5, [14, 31, 46]),
                (17.5, [19, 43, 64]),
                (22.5, [25, 56, 82]),
                (27.5, [30, 68, 101]),
            ],
        ),
        (
            sup(&r("b"), &x_two_two),
            vec![
                (10.0, [13, 29, 41]),
                (12.0, [16, 35, 49]),
                (14.0, [19, 41, 57]),
                (18.0, [24, 52, 74]),
                (20.0, [27, 58, 82]),
                (24.0, [32, 70, 99]),
                (28.0, [37, 82, 115]),
                (32.0, [42, 93, 131]),
                (40.0, [53, 116, 164]),
                (54.0, [72, 157, 222]),
                (50.0, [66, 146, 205]),
                (12.5, [17, 36, 51]),
                (17.5, [23, 51, 72]),
                (22.5, [30, 66, 92]),
                (27.5, [36, 80, 113]),
            ],
        ),
    ];
    let mut misses = Vec::new();
    for (body, points) in &drawn {
        for (size, theirs) in points {
            let ours = equation_line_baselines(m, body, *size);
            for (o, t) in ours.iter().zip(theirs) {
                let off = (o - f64::from(*t)).abs();
                if off > 1.0 + 1e-9 {
                    return Err(format!("{body} at {size} pt: {ours:?}, drawn {theirs:?}").into());
                }
                if off > 1e-9 {
                    misses.push(format!("{body} at {size} pt: {ours:?}, drawn {theirs:?}"));
                }
            }
        }
    }
    // `b` squared beside Calibri `H` at 20 pt, at 14 to 31 pt.
    misses.extend(sweep_misses(m, &sup(&r("b"), &two), &SWEEP_SUP2));
    if misses.len() <= 7 {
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

pub(super) const SWEEP_SUP2: [[u16; 3]; 35] = [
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
    [23, 53, 78],
    [24, 54, 79],
    [24, 55, 80],
    [25, 56, 81],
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

/// The same boxes for the three radicals: the second and third
/// baselines, each a step of the text's share below an equation line
/// ([`typecore_text::EQUATION_SET_LINE_BELOW_EM`]) plus what the next
/// line takes above. With the 0.2609 of a line whose text sets both parts
/// 15 of these 60 baselines are a point low.
pub(super) fn a_line_holding_a_radical_steps_by_the_smaller_share_below(
    bytes: &[u8],
) -> Result<(), Failed> {
    let face = equation_face(bytes);
    let m = &measurer(&face);
    const SIZES: [f64; 10] = [10.0, 12.0, 14.0, 18.0, 20.0, 24.0, 28.0, 32.0, 40.0, 54.0];
    let sqrt = |body: &str| {
        format!(
            "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{body}</m:e></m:rad>"
        )
    };
    let drawn: [(String, [[u16; 2]; 10]); 3] = [
        (
            sqrt(&r("x")),
            [
                [22, 34],
                [26, 40],
                [30, 47],
                [39, 61],
                [43, 67],
                [52, 81],
                [61, 94],
                [70, 108],
                [87, 135],
                [117, 182],
            ],
        ),
        (
            sqrt(&r("b")),
            [
                [24, 36],
                [29, 43],
                [34, 50],
                [43, 65],
                [48, 72],
                [57, 86],
                [67, 100],
                [77, 115],
                [96, 143],
                [129, 194],
            ],
        ),
        (
            format!(
                "<m:rad><m:deg>{}</m:deg><m:e>{}</m:e></m:rad>",
                r("3"),
                r("x+1")
            ),
            [
                [24, 35],
                [28, 43],
                [33, 50],
                [42, 64],
                [47, 71],
                [56, 85],
                [66, 99],
                [75, 113],
                [94, 142],
                [127, 191],
            ],
        ),
    ];
    let mut misses = Vec::new();
    for (body, points) in &drawn {
        for (size, [second, third]) in SIZES.iter().zip(points) {
            let [_, ours_second, ours_third] = equation_line_baselines(m, body, *size);
            for (ours, theirs, which) in [
                (ours_second, second, "second"),
                (ours_third, third, "third"),
            ] {
                if (ours - f64::from(*theirs)).abs() > 1e-9 {
                    misses.push(format!(
                        "{body} at {size} pt: {which} {ours}, drawn {theirs}"
                    ));
                }
            }
        }
    }
    if misses.is_empty() {
        Ok(())
    } else {
        Err(misses.join("\n").into())
    }
}

/// Lines of Calibri `H` and an inline equation at 10 to 54 pt, three to a
/// top-anchored box, as PowerPoint 16.113 for Mac drew them in its own
/// PDF: the first baseline, in whole points below the block's top, for a
/// fraction, a nested fraction, two matrices and three radicals, and the
/// second for the fraction and the 2x2 matrix, whose boxes set both. The
/// room above an equation and a radical's reach above its rule are what
/// they test: a room of 0.15 em sets twelve of them a point low (the 2x2
/// matrix's first at 12, 20 and 28 pt, the 3x2 matrix's at 54 pt, five
/// radical ones, and the fraction's second at 12 and 32 pt and the 2x2
/// matrix's at 54 pt), and a radical box that stops at its rule sets 18 of
/// the 30 radical ones one or two points high.
pub(super) fn a_line_holding_a_fraction_a_matrix_or_a_radical_sits_where_powerpoint_sets_it(
    bytes: &[u8],
) -> Result<(), Failed> {
    let face = equation_face(bytes);
    let m = &measurer(&face);
    const SIZES: [f64; 10] = [10.0, 12.0, 14.0, 18.0, 20.0, 24.0, 28.0, 32.0, 40.0, 54.0];
    let sqrt = |body: &str| {
        format!(
            "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{body}</m:e></m:rad>"
        )
    };
    let firsts: [(String, [u8; 10]); 7] = [
        (
            frac(&r("a"), &r("b")),
            [11, 13, 15, 20, 22, 26, 31, 35, 44, 59],
        ),
        (
            frac(&r("a"), &frac(&r("b"), &r("c"))),
            [11, 13, 15, 20, 22, 26, 31, 35, 44, 59],
        ),
        (
            matrix(&[&["a", "b"], &["c", "d"]]),
            [14, 16, 19, 25, 27, 33, 38, 44, 55, 74],
        ),
        (
            matrix(&[&["a", "b"], &["c", "d"], &["e", "f"]]),
            [21, 25, 29, 37, 41, 50, 58, 66, 83, 111],
        ),
        (sqrt(&r("x")), [10, 12, 13, 17, 19, 23, 27, 31, 38, 52]),
        (sqrt(&r("b")), [11, 13, 15, 19, 21, 26, 30, 34, 43, 58]),
        (
            format!(
                "<m:rad><m:deg>{}</m:deg><m:e>{}</m:e></m:rad>",
                r("3"),
                r("x+1")
            ),
            [10, 13, 15, 19, 21, 25, 29, 34, 42, 57],
        ),
    ];
    let seconds: [(String, [u8; 10]); 2] = [
        (
            frac(&r("a"), &r("b")),
            [27, 32, 38, 49, 54, 65, 76, 86, 108, 146],
        ),
        (
            matrix(&[&["a", "b"], &["c", "d"]]),
            [34, 41, 48, 61, 68, 82, 95, 109, 136, 183],
        ),
    ];
    let mut misses = Vec::new();
    for (body, drawn) in &firsts {
        for (size, point) in SIZES.iter().zip(drawn) {
            let [first, _, _] = equation_line_baselines(m, body, *size);
            if (first - f64::from(*point)).abs() > 1e-9 {
                misses.push(format!("{body} at {size} pt: first {first}, drawn {point}"));
            }
        }
    }
    for (body, drawn) in &seconds {
        for (size, point) in SIZES.iter().zip(drawn) {
            let [_, second, _] = equation_line_baselines(m, body, *size);
            if (second - f64::from(*point)).abs() > 1e-9 {
                misses.push(format!(
                    "{body} at {size} pt: second {second}, drawn {point}"
                ));
            }
        }
    }
    if misses.is_empty() {
        Ok(())
    } else {
        Err(misses.join("\n").into())
    }
}
