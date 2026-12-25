//! R3: a number in a field that takes a unit, written as the unit string that reads back as
//! the same integer (`docs/design/import-restructuring.md`, R3).
//!
//! A length is written in the first of `pt`, `cm`, `in` and `mm` that shows it exactly in two
//! decimals, else in `emu`; a font size in `pt`, an angle in `deg` and a percent in `%`. The
//! property tests below are the proof: every value printed reads back as itself through the
//! registry's own reading ([`typecore_registry::units::lexical`]), so no deck needs one.

use typecore_registry::node::Prop;

/// What a unit field holds, by the value type of its binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnitKind {
    /// EMU.
    Length,
    /// Hundredths of a point.
    Points,
    /// 60,000ths of a degree.
    Angle,
    /// Thousandths of a percent.
    Percent,
}

/// The unit kind of a field whose value type is `ty`, or `None` for a value a bare number is
/// meant for.
pub(crate) fn unit_kind(ty: &str) -> Option<UnitKind> {
    match ty {
        "units::Emu" | "units::Measure" | "units::AdjCoordinate" => Some(UnitKind::Length),
        "units::TextPoint" | "units::FontSize" => Some(UnitKind::Points),
        "units::Angle" => Some(UnitKind::Angle),
        "units::Percent" => Some(UnitKind::Percent),
        _ => None,
    }
}

/// The value type a unit kind is read back by.
#[cfg(test)]
fn value_type(kind: UnitKind) -> &'static str {
    match kind {
        UnitKind::Length => "units::Emu",
        UnitKind::Points => "units::FontSize",
        UnitKind::Angle => "units::Angle",
        UnitKind::Percent => "units::Percent",
    }
}

/// EMU in 0.01 of each length unit, in the order a length is tried.
const LENGTH_STEPS: &[(&str, i64)] = &[("pt", 127), ("cm", 3_600), ("in", 9_144), ("mm", 360)];

/// `n` hundredths as a decimal with at most two places: `84225` is `842.25`.
fn hundredths(n: i64) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let n = n.unsigned_abs();
    let (whole, frac) = (n / 100, n % 100);
    match frac {
        0 => format!("{sign}{whole}"),
        f if f % 10 == 0 => format!("{sign}{whole}.{}", f / 10),
        f => format!("{sign}{whole}.{f:02}"),
    }
}

/// A length of `emu` EMU as a unit string.
pub(crate) fn length(emu: i64) -> String {
    for (unit, step) in LENGTH_STEPS {
        if emu % step == 0 {
            return format!("{}{unit}", hundredths(emu / step));
        }
    }
    format!("{emu}emu")
}

/// The shortest decimal of `n / per` that reads back as `n`: `per` divides into a value a
/// float holds exactly enough for the reading to round back.
fn ratio(n: i64, per: f64) -> String {
    let x = n as f64 / per;
    if x.fract() == 0.0 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

/// `value` (an integer in the field's own unit) as the unit string of `kind`, or `None` when
/// the value is no integer.
pub(crate) fn print(kind: UnitKind, value: f64) -> Option<String> {
    if value.fract() != 0.0 || !value.is_finite() || value.abs() >= 9.0e15 {
        return None;
    }
    let n = value as i64;
    Some(match kind {
        UnitKind::Length => length(n),
        UnitKind::Points => format!("{}pt", hundredths(n)),
        UnitKind::Angle => format!("{}deg", ratio(n, 60_000.0)),
        UnitKind::Percent => format!("{}%", ratio(n, 1_000.0)),
    })
}

/// Every bare number under `value` (a number, or the numbers of an object or list) written
/// as a unit string of `kind`. Returns how many it wrote.
pub(crate) fn print_leaves(kind: UnitKind, value: &mut Prop) -> usize {
    match value {
        Prop::Number(x) => match print(kind, *x) {
            Some(s) => {
                *value = Prop::String(s);
                1
            }
            None => 0,
        },
        Prop::Object(o) => o.values_mut().map(|v| print_leaves(kind, v)).sum(),
        Prop::List(items) => items.iter_mut().map(|v| print_leaves(kind, v)).sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::iter;
    use typecore_registry::units::lexical;

    fn reads_back(kind: UnitKind, v: i64) -> bool {
        let printed = print(kind, v as f64).expect("an integer prints");
        lexical(value_type(kind), &Prop::String(printed.clone())).as_deref()
            == Ok(v.to_string().as_str())
    }

    #[test]
    fn a_length_takes_the_first_unit_that_shows_it_exactly() {
        assert_eq!(length(10_696_575), "842.25pt");
        assert_eq!(length(12_700), "1pt");
        assert_eq!(length(0), "0pt");
        assert_eq!(length(360_000), "1cm");
        assert_eq!(length(914_400), "72pt");
        // 0.01in is 72 hundredths of a point, so a length in inches always shows in points.
        assert_eq!(length(9_144), "0.72pt");
        assert_eq!(length(36_000), "0.1cm");
        assert_eq!(length(360), "0.01mm");
        assert_eq!(length(-1_270), "-0.1pt");
        assert_eq!(length(1), "1emu");
        assert_eq!(print(UnitKind::Points, 1050.0).as_deref(), Some("10.5pt"));
        assert_eq!(
            print(UnitKind::Angle, 5_400_000.0).as_deref(),
            Some("90deg")
        );
        assert_eq!(print(UnitKind::Percent, 75_000.0).as_deref(), Some("75%"));
        assert_eq!(print(UnitKind::Percent, 1.0).as_deref(), Some("0.001%"));
        assert_eq!(print(UnitKind::Length, 0.5), None);
    }

    /// The three tests below prove that every value from 0 to 2^24, and its negative, reads back as
    /// itself, without printing each of them. A text is read as the float nearest to the decimal it
    /// states, times what its unit holds, rounded to an integer.
    ///
    /// A length that a unit divides is printed in that unit; there are few of those, and each is
    /// read back. Any other is an integer in `emu`, which a float holds exactly.
    ///
    /// For a size, an angle and a percent `v` the claim has two halves:
    ///
    /// - the text states `v / per`, or a decimal whose nearest float is the one nearest to it. A
    ///   size joins its whole part, an integer, and its fraction, which is chosen without a look at
    ///   the whole part; an angle and a percent are the standard library's text of that float,
    ///   which reads back as the same float. So a text goes wrong by its fraction or by where its
    ///   whole part gains a digit: each fraction is read back after the whole parts on both sides
    ///   of every such place;
    /// - that float times `per` rounds to `v`: worked out for every `v`.
    ///
    /// A negative value is the same text behind a minus sign, and its float the negative one.
    const LIMIT: i64 = 1 << 24;

    fn assert_reads_back(kind: UnitKind, v: i64) {
        assert!(reads_back(kind, v), "{kind:?} {v}");
        assert!(reads_back(kind, -v), "{kind:?} -{v}");
    }

    /// 0, the powers of ten up to `limit` with the number before each, and `limit`.
    fn every_number_of_digits(limit: i64) -> Vec<i64> {
        let powers = iter::successors(Some(1), |power| Some(power * 10));
        let mut numbers: Vec<i64> = powers
            .take_while(|power| *power <= limit)
            .flat_map(|power| [power - 1, power])
            .chain([limit])
            .collect();
        numbers.dedup();
        numbers
    }

    #[test]
    fn every_length_to_2_24_reads_back_as_itself() {
        for (unit, step) in LENGTH_STEPS {
            for hundredths in 0..=LIMIT / step {
                let v = hundredths * step;
                assert!(!length(v).ends_with("emu"), "{v} shows in {unit}");
                assert_reads_back(UnitKind::Length, v);
            }
        }
        for v in every_number_of_digits(LIMIT) {
            assert_reads_back(UnitKind::Length, v);
        }
    }

    #[test]
    fn the_float_nearest_to_a_value_in_its_unit_rounds_to_every_value_to_2_24() {
        for per in [100.0, 1_000.0, 60_000.0] {
            let mut v = 0.0;
            while v <= LIMIT as f64 {
                let read: f64 = v / per * per;
                assert!((read - v).abs() < 1e-6, "{v} in {per}ths reads as {read}");
                v += 1.0;
            }
        }
    }

    #[test]
    fn every_fraction_reads_back_after_whole_parts_of_every_number_of_digits() {
        for (kind, per) in [
            (UnitKind::Points, 100),
            (UnitKind::Percent, 1_000),
            (UnitKind::Angle, 60_000),
        ] {
            for whole in every_number_of_digits(LIMIT / per) {
                for fraction in 0..per {
                    assert_reads_back(kind, whole * per + fraction);
                }
            }
        }
    }

    #[test]
    fn values_above_2_24_read_back_as_themselves() {
        // A fixed stride through the range a slide's lengths reach (51,206,400 EMU is the
        // largest slide side) and beyond, and the values next to each unit's steps.
        let mut v: i64 = 1 << 24;
        while v < 1 << 40 {
            for d in [-1, 0, 1, 127, 360, 3_600, 9_144] {
                for kind in [
                    UnitKind::Length,
                    UnitKind::Points,
                    UnitKind::Angle,
                    UnitKind::Percent,
                ] {
                    assert!(reads_back(kind, v + d), "{kind:?} {}", v + d);
                }
            }
            v = v * 3 / 2 + 7;
        }
    }
}
