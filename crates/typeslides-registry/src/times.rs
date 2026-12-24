//! Times of a media file as an author states them and as a file writes them
//! (`ST_UniversalTimeOffset`, [MS-PPTX] 2.3.4.6).

use typecore_registry::node::Prop;

/// A time an author states as the file writes it: seconds as whole milliseconds, or a
/// string already in the file's notation (`ST_UniversalTimeOffset`, [MS-PPTX] 2.3.4.6), kept as
/// written. `None` for anything else.
pub(crate) fn time_of(p: &Prop) -> Option<String> {
    match p {
        Prop::Number(n) if n.is_finite() && *n >= 0.0 => {
            // Whole milliseconds, as a new value is written.
            #[allow(clippy::cast_possible_truncation)]
            let ms = (n * 1000.0).round() as i64;
            Some(ms.to_string())
        }
        Prop::String(s) if is_time_offset(s) => Some(s.clone()),
        _ => None,
    }
}

/// Whether `s` is an `ST_UniversalTimeOffset`: a decimal, a sign allowed, then a unit of `h`,
/// `min`, `s`, `ms`, `µs` or `ns`, or none for milliseconds.
fn is_time_offset(s: &str) -> bool {
    let number = s
        .strip_suffix("min")
        .or_else(|| s.strip_suffix("ms"))
        .or_else(|| s.strip_suffix("µs"))
        .or_else(|| s.strip_suffix("ns"))
        .or_else(|| s.strip_suffix('h'))
        .or_else(|| s.strip_suffix('s'))
        .unwrap_or(s);
    let digits = number.strip_prefix('-').unwrap_or(number);
    let mut parts = digits.splitn(2, '.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

/// The milliseconds an `ST_UniversalTimeOffset` states.
pub(crate) fn ms_of(s: &str) -> Option<f64> {
    let (number, per_ms) = [
        ("min", 60_000.0),
        ("ms", 1.0),
        ("µs", 0.001),
        ("ns", 0.000_001),
        ("h", 3_600_000.0),
        ("s", 1000.0),
    ]
    .iter()
    .find_map(|(unit, per)| s.strip_suffix(unit).map(|n| (n, *per)))
    .unwrap_or((s, 1.0));
    number.parse::<f64>().ok().map(|n| n * per_ms)
}
