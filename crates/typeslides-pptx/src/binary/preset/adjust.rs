//! The adjustments of a preset ([MS-ODRAW] 2.3.6.10 to 2.3.6.17): an older shape type states where
//! its handles stand in a square of 21600 units, DrawingML how long a part is, mostly as a share of
//! the shape's shorter side. PowerPoint 16.114 converts them by the rules here
//! (`testing/powerpoint-probes/binary-ppt`).

use std::fmt::Write;

use crate::binary::escher::{Props, prop};

/// The side of the square an older shape type is drawn in.
const UNITS: i32 = 21_600;

/// What an adjustment of a preset is a share of.
#[derive(Debug, Clone, Copy)]
enum Of {
    /// The side it runs along.
    Side,
    /// The shorter side, where it runs along the width.
    Width,
    /// The shorter side, where it runs along the height.
    Height,
}

/// An adjustment of a preset: what it is a share of, its value where the older ones are 0, and how
/// often each older one, by its number from 0, is added to it.
struct Rule(Of, i32, &'static [(usize, i32)]);

/// What a rule starts from where its part is measured from the middle; from the far side it starts
/// from [`UNITS`].
const HALF: i32 = UNITS / 2;
const FIRST: &[(usize, i32)] = &[(0, 1)];
const SECOND: &[(usize, i32)] = &[(1, 1)];
const THIRD: &[(usize, i32)] = &[(2, 1)];
const LESS_FIRST: &[(usize, i32)] = &[(0, -1)];
const LESS_SECOND: &[(usize, i32)] = &[(1, -1)];
const LESS_THIRD: &[(usize, i32)] = &[(2, -1)];
/// For a part the handle moves on both sides at once.
const LESS_FIRST_TWICE: &[(usize, i32)] = &[(0, -2)];
const LESS_SECOND_TWICE: &[(usize, i32)] = &[(1, -2)];
const LESS_FOURTH_TWICE: &[(usize, i32)] = &[(3, -2)];
/// The width of a curved arrow, whose two handles stand on its head.
const CURVED: &[(usize, i32)] = &[(0, -1), (1, 2)];

/// The older adjustments of shape type `t` where a shape states none, and the rules that make those
/// of its preset; `None` for a type whose preset takes none of them.
fn rules(t: u16) -> Option<(&'static [i32], &'static [Rule])> {
    use Of::{Height, Side, Width};
    Some(match t {
        2 | 21 | 185 => (&[3600], &[Rule(Side, 0, FIRST)]),
        5 | 34 | 38 | 184 => (&[10_800], &[Rule(Side, 0, FIRST)]),
        10 => (&[6326], &[Rule(Side, 0, FIRST)]),
        11 | 16 | 183 => (&[5400], &[Rule(Side, 0, FIRST)]),
        84 | 97 | 98 => (&[2700], &[Rule(Side, 0, FIRST)]),
        186 => (&[1800], &[Rule(Side, 0, FIRST)]),
        7 | 9 => (&[5400], &[Rule(Width, 0, FIRST)]),
        22 => (&[5400], &[Rule(Height, 0, FIRST)]),
        85 | 86 => (&[1800], &[Rule(Height, 0, FIRST)]),
        15 | 55 => (&[16_200], &[Rule(Width, UNITS, LESS_FIRST)]),
        58 => (&[2538], &[Rule(Side, HALF, LESS_FIRST)]),
        59 | 60 | 92 => (&[2700], &[Rule(Side, HALF, LESS_FIRST)]),
        187 => (&[8100], &[Rule(Side, HALF, LESS_FIRST)]),
        65 => (&[18_900], &[Rule(Side, UNITS, LESS_FIRST)]),
        // The mouth, whose handle stands at 16515 where it is straight.
        96 => (&[17_520], &[Rule(Side, -16_515, FIRST)]),
        35 | 39 => (
            &[10_800, 10_800],
            &[Rule(Side, 0, FIRST), Rule(Side, 0, SECOND)],
        ),
        36 | 40 => (
            &[10_800, 10_800, 10_800],
            &[
                Rule(Side, 0, FIRST),
                Rule(Side, 0, SECOND),
                Rule(Side, 0, THIRD),
            ],
        ),
        // The points of a callout's line, which the preset counts from the other end.
        41 | 44 | 47 | 50 => (
            &[-8280, 24_300, -1800, 4050],
            &[
                Rule(Side, 0, &[(3, 1)]),
                Rule(Side, 0, THIRD),
                Rule(Side, 0, SECOND),
                Rule(Side, 0, FIRST),
            ],
        ),
        42 | 45 | 48 | 51 => (
            &[-10_080, 24_300, -3600, 4050, -1800, 4050],
            &[
                Rule(Side, 0, &[(5, 1)]),
                Rule(Side, 0, &[(4, 1)]),
                Rule(Side, 0, &[(3, 1)]),
                Rule(Side, 0, THIRD),
                Rule(Side, 0, SECOND),
                Rule(Side, 0, FIRST),
            ],
        ),
        43 | 46 | 49 | 52 => (
            &[23_400, 24_400, 25_200, 21_600, 25_200, 4050, 23_400, 4050],
            &[
                Rule(Side, 0, &[(7, 1)]),
                Rule(Side, 0, &[(6, 1)]),
                Rule(Side, 0, &[(5, 1)]),
                Rule(Side, 0, &[(4, 1)]),
                Rule(Side, 0, &[(3, 1)]),
                Rule(Side, 0, THIRD),
                Rule(Side, 0, SECOND),
                Rule(Side, 0, FIRST),
            ],
        ),
        53 => (
            &[5400, 2700],
            &[Rule(Side, 0, SECOND), Rule(Side, UNITS, LESS_FIRST_TWICE)],
        ),
        54 => (
            &[5400, 18_900],
            &[
                Rule(Side, UNITS, LESS_SECOND),
                Rule(Side, UNITS, LESS_FIRST_TWICE),
            ],
        ),
        107 => (
            &[5400, 5400, 18_900],
            &[
                Rule(Side, 0, SECOND),
                Rule(Side, UNITS, LESS_FIRST_TWICE),
                Rule(Side, UNITS, LESS_THIRD),
            ],
        ),
        108 => (
            &[5400, 16_200, 2700],
            &[
                Rule(Side, UNITS, LESS_SECOND),
                Rule(Side, UNITS, LESS_FIRST_TWICE),
                Rule(Side, 0, THIRD),
            ],
        ),
        // The tip of a callout's tail, which the preset measures from the middle.
        61 | 62 | 63 | 106 => (
            &[1350, 25_920],
            &[Rule(Side, -HALF, FIRST), Rule(Side, -HALF, SECOND)],
        ),
        64 => (
            &[2809, 10_800],
            &[Rule(Side, 0, FIRST), Rule(Side, -HALF, SECOND)],
        ),
        188 => (
            &[1404, 10_800],
            &[Rule(Side, 0, FIRST), Rule(Side, -HALF, SECOND)],
        ),
        // Arrows: how thick the shaft is, then how long the head.
        13 | 94 => (
            &[16_200, 5400],
            &[
                Rule(Side, UNITS, LESS_SECOND_TWICE),
                Rule(Width, UNITS, LESS_FIRST),
            ],
        ),
        66 => (
            &[5400, 5400],
            &[Rule(Side, UNITS, LESS_SECOND_TWICE), Rule(Width, 0, FIRST)],
        ),
        67 => (
            &[16_200, 5400],
            &[
                Rule(Side, UNITS, LESS_SECOND_TWICE),
                Rule(Height, UNITS, LESS_FIRST),
            ],
        ),
        68 => (
            &[5400, 5400],
            &[Rule(Side, UNITS, LESS_SECOND_TWICE), Rule(Height, 0, FIRST)],
        ),
        69 => (
            &[4320, 5400],
            &[Rule(Side, UNITS, LESS_SECOND_TWICE), Rule(Width, 0, FIRST)],
        ),
        70 => (
            &[5400, 4320],
            &[Rule(Side, UNITS, LESS_FIRST_TWICE), Rule(Height, 0, SECOND)],
        ),
        // Callouts with arrows: the shaft, half the head, the head's length and the box.
        77 => (
            &[7200, 5400, 3600, 8100],
            &[
                Rule(Height, UNITS, LESS_FOURTH_TWICE),
                Rule(Height, HALF, LESS_SECOND),
                Rule(Width, 0, THIRD),
                Rule(Side, UNITS, LESS_FIRST),
            ],
        ),
        78 => (
            &[14_400, 5400, 18_000, 8100],
            &[
                Rule(Height, UNITS, LESS_FOURTH_TWICE),
                Rule(Height, HALF, LESS_SECOND),
                Rule(Width, UNITS, LESS_THIRD),
                Rule(Side, 0, FIRST),
            ],
        ),
        79 => (
            &[7200, 5400, 3600, 8100],
            &[
                Rule(Width, UNITS, LESS_FOURTH_TWICE),
                Rule(Width, HALF, LESS_SECOND),
                Rule(Height, 0, THIRD),
                Rule(Side, UNITS, LESS_FIRST),
            ],
        ),
        80 => (
            &[14_400, 5400, 18_000, 8100],
            &[
                Rule(Width, UNITS, LESS_FOURTH_TWICE),
                Rule(Width, HALF, LESS_SECOND),
                Rule(Height, UNITS, LESS_THIRD),
                Rule(Side, 0, FIRST),
            ],
        ),
        81 => (
            &[5400, 5400, 2700, 8100],
            &[
                Rule(Height, UNITS, LESS_FOURTH_TWICE),
                Rule(Height, HALF, LESS_SECOND),
                Rule(Width, 0, THIRD),
                Rule(Side, UNITS, LESS_FIRST_TWICE),
            ],
        ),
        82 => (
            &[5400, 5400, 2700, 8100],
            &[
                Rule(Width, UNITS, LESS_FOURTH_TWICE),
                Rule(Width, HALF, LESS_SECOND),
                Rule(Height, 0, THIRD),
                Rule(Side, UNITS, LESS_FIRST_TWICE),
            ],
        ),
        87 | 88 => (
            &[1800, 10_800],
            &[Rule(Height, 0, FIRST), Rule(Side, 0, SECOND)],
        ),
        102 => (
            &[12_960, 19_440, 14_400],
            &[
                Rule(Height, -UNITS, CURVED),
                Rule(Height, UNITS, LESS_FIRST),
                Rule(Width, UNITS, LESS_THIRD),
            ],
        ),
        103 => (
            &[12_960, 19_440, 7200],
            &[
                Rule(Height, -UNITS, CURVED),
                Rule(Height, UNITS, LESS_FIRST),
                Rule(Width, 0, THIRD),
            ],
        ),
        104 => (
            &[12_960, 19_440, 7200],
            &[
                Rule(Width, -UNITS, CURVED),
                Rule(Width, UNITS, LESS_FIRST),
                Rule(Height, 0, THIRD),
            ],
        ),
        105 => (
            &[12_960, 19_440, 14_400],
            &[
                Rule(Width, -UNITS, CURVED),
                Rule(Width, UNITS, LESS_FIRST),
                Rule(Height, UNITS, LESS_THIRD),
            ],
        ),
        _ => return None,
    })
}

/// How many of its older adjustments the preset of shape type `t` takes.
pub(crate) fn taken(t: u16) -> usize {
    rules(t).map_or(0, |(defaults, _)| defaults.len())
}

/// The adjustments (`a:gd`) of the preset of a shape of type `t`, `width` by `height`, that states
/// the properties `props`.
pub(crate) fn adjustments(t: u16, props: &Props, width: f64, height: f64) -> String {
    let Some((defaults, rules)) = rules(t) else {
        return String::new();
    };
    let older = |n: usize| {
        let stated = u16::try_from(n)
            .ok()
            .and_then(|n| props.get(prop::ADJUST_FIRST + n));
        f64::from(stated.map_or(defaults[n], |v| v as i32))
    };
    let shorter = width.min(height);
    let share = |side: f64| if shorter > 0.0 { side / shorter } else { 1.0 };
    let mut out = String::new();
    for (i, Rule(of, base, parts)) in rules.iter().enumerate() {
        let units: f64 = parts
            .iter()
            .map(|(n, times)| older(*n) * f64::from(*times))
            .sum();
        let share = match of {
            Of::Side => 1.0,
            Of::Width => share(width),
            Of::Height => share(height),
        };
        let value = share * (units + f64::from(*base)) / f64::from(UNITS) * 100_000.0;
        let value = value
            .round()
            .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
        // The only adjustment of a connector is numbered too.
        let number = if rules.len() > 1 || matches!(t, 34 | 38) {
            (i + 1).to_string()
        } else {
            String::new()
        };
        let _ = write!(out, "<a:gd name=\"adj{number}\" fmla=\"val {value}\"/>");
    }
    out
}

#[cfg(test)]
mod tests;
