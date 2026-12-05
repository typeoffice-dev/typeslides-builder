//! The JavaScript conversions an expansion repeats, so a value a deck gives comes out as
//! the JSX runtime wrote it: a number as `String(n)` spells it, a condition as `if` reads it.

use typecore_registry::node::Prop;

/// `String(n)`: the shortest digits that read back as `n`, in fixed notation from 1e-6 up
/// to 1e21 and in exponent notation outside it.
pub(crate) fn number(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if n == 0.0 {
        return "0".into();
    }
    let sign = if n < 0.0 { "-" } else { "" };
    // `{:e}` gives the shortest round-trip digits: `d[.ddd]e<exp>`.
    let e = format!("{:e}", n.abs());
    let (mantissa, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let exp: i32 = exp.parse().unwrap_or(0);
    let k = digits.len() as i32;
    // The position of the decimal point after the first digit, as ECMA-262 names it `n`.
    let point = exp + 1;
    let body = if k <= point && point <= 21 {
        format!("{digits}{}", "0".repeat((point - k) as usize))
    } else if 0 < point && point <= 21 {
        let (int, frac) = digits.split_at(point as usize);
        format!("{int}.{frac}")
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", "0".repeat((-point) as usize))
    } else {
        let (first, rest) = digits.split_at(1);
        let exp = point - 1;
        let exp = if exp < 0 {
            format!("-{}", -exp)
        } else {
            format!("+{exp}")
        };
        if rest.is_empty() {
            format!("{first}e{exp}")
        } else {
            format!("{first}.{rest}e{exp}")
        }
    };
    format!("{sign}{body}")
}

/// `String(value)` for a value a deck gives as text: a string as it is, a number as
/// [`number`] spells it, a boolean as `true` or `false`, `null` as `null`.
pub(crate) fn string(value: &Prop) -> String {
    match value {
        Prop::String(s) => s.clone(),
        Prop::Number(n) => number(*n),
        Prop::Bool(b) => b.to_string(),
        Prop::Null => "null".into(),
        Prop::List(items) => items
            .iter()
            .map(|i| match i {
                Prop::Null => String::new(),
                other => string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Prop::Object(_) => "[object Object]".into(),
    }
}

/// Whether JavaScript reads `value` as true.
pub(crate) fn truthy(value: &Prop) -> bool {
    match value {
        Prop::Null => false,
        Prop::Bool(b) => *b,
        Prop::Number(n) => *n != 0.0 && !n.is_nan(),
        Prop::String(s) => !s.is_empty(),
        Prop::List(_) | Prop::Object(_) => true,
    }
}

/// `Math.round(x)`: the nearest integer, a half going up.
pub(crate) fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_spelled_as_javascript_spells_them() {
        for (n, s) in [
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (42.0, "42"),
            (-3.5, "-3.5"),
            (0.1, "0.1"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1500.0, "1500"),
            (123456789.0, "123456789"),
            (1e21, "1e+21"),
            (1.5e21, "1.5e+21"),
            (1e20, "100000000000000000000"),
            (0.000001, "0.000001"),
            (0.0000001, "1e-7"),
            (1.25e-7, "1.25e-7"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
        ] {
            assert_eq!(number(n), s, "{n}");
        }
    }

    #[test]
    fn math_round_takes_a_half_up() {
        assert_eq!(round(0.5), 1.0);
        assert_eq!(round(1.5), 2.0);
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(-0.5), 0.0);
        assert_eq!(round(1.4999), 1.0);
    }
}
