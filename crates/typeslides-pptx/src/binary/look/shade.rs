//! A shade: a fill that runs from one colour to another ([MS-ODRAW] 2.3.7).

use std::fmt::Write;

use super::array;
use crate::binary::escher::{Color, Props, prop};
use crate::binary::record::u32_at;
use crate::binary::xml::Context;

/// The most colours a shade lists beside its two own, far more than a dialog sets.
const COLOURS: usize = 256;

/// A colour of a shade, as an element, and where along the shade it stands, from 0 to 1.
type Stop = (f64, String);

/// The shade of a property table whose fill is one, of the type `ty`.
pub(super) fn shade_xml(props: &Props, cx: &Context<'_>, ty: u32) -> String {
    let focus = props.get(prop::FILL_FOCUS).map_or(0, |v| v as i32);
    let mut stops = String::new();
    for (at, colour) in focused(
        &colours(props, cx),
        f64::from(focus.clamp(-100, 100)) / 100.0,
    ) {
        let _ = write!(stops, "<a:gs pos=\"{}\">{colour}</a:gs>", hundredths(at));
    }
    let direction = match ty {
        5 => centred(props, "rect"),
        6 => centred(props, "shape"),
        _ => {
            let angle = props
                .get(prop::FILL_ANGLE)
                .map_or(0.0, |v| f64::from(v as i32) / 65536.0);
            let ang = ((90.0 - angle).rem_euclid(360.0) * 60_000.0).round() as i64;
            format!("<a:lin ang=\"{ang}\" scaled=\"{}\"/>", u8::from(ty == 7))
        }
    };
    let turns = u8::from(super::turns_with_shape(props));
    format!(
        "<a:gradFill rotWithShape=\"{turns}\"><a:gsLst>{stops}</a:gsLst>{direction}</a:gradFill>"
    )
}

/// Thousandths of a percent of the fraction `part`.
fn hundredths(part: f64) -> i64 {
    (part * 100_000.0).round() as i64
}

/// A shade from the rectangle `fillToLeft` to `fillToBottom` out to the edges of the shape, along
/// the path `path`.
fn centred(props: &Props, path: &str) -> String {
    let edge = |id: u16| hundredths(props.get(id).map_or(0.0, |v| f64::from(v as i32) / 65536.0));
    let mut insets = String::new();
    for (name, inset) in [
        ("l", edge(prop::FILL_TO_LEFT)),
        ("t", edge(prop::FILL_TO_TOP)),
        ("r", 100_000 - edge(prop::FILL_TO_RIGHT)),
        ("b", 100_000 - edge(prop::FILL_TO_BOTTOM)),
    ] {
        if inset != 0 {
            let _ = write!(insets, " {name}=\"{inset}\"");
        }
    }
    format!("<a:path path=\"{path}\"><a:fillToRect{insets}/></a:path>")
}

/// The colours of a shade from the first, the fill's own, to the last, the back's. Between them, or
/// in their place, stand the ones the shade lists with their places (`fillShadeColors`).
fn colours(props: &Props, cx: &Context<'_>) -> Vec<Stop> {
    let first = Color::read(props.get(prop::FILL_COLOR).unwrap_or(0x00FF_FFFF));
    let last = Color::read(props.get(prop::FILL_BACK_COLOR).unwrap_or(0x00FF_FFFF));
    let (from, to) = (
        props.get(prop::FILL_OPACITY),
        props.get(prop::FILL_BACK_OPACITY),
    );
    // A colour between the two is as clear as its place between them.
    let opacity = |at: f64| {
        let whole = f64::from(0x0001_0000);
        let (from, to) = match (from, to) {
            (None, None) => return None,
            (from, to) => (from.map_or(whole, f64::from), to.map_or(whole, f64::from)),
        };
        Some((from + (to - from) * at).round() as u32)
    };
    let mut stops: Vec<Stop> = Vec::new();
    if let Some((count, 8, data)) = props.complex(prop::FILL_SHADE_COLORS).and_then(array) {
        for at in 0..count.min(COLOURS) {
            let (Some(colour), Some(place)) = (u32_at(data, at * 8), u32_at(data, at * 8 + 4))
            else {
                break;
            };
            // The places ascend; one that does not stands where the last one stood.
            let before = stops.last().map_or(0.0, |(at, _)| *at);
            let place = (f64::from(place as i32) / 65536.0).clamp(before, 1.0);
            let colour = cx
                .colors
                .color(Color::read(colour), opacity(place), Some(first));
            stops.push((place, colour));
        }
    }
    if stops.first().is_none_or(|(at, _)| *at > 0.0) {
        stops.insert(0, (0.0, cx.colors.color(first, from, None)));
    }
    if stops.last().is_none_or(|(at, _)| *at < 1.0) {
        stops.push((1.0, cx.colors.color(last, to, Some(first))));
    }
    stops
}

/// The colours `stops` where the focus `focus` puts them: from 0 up the last colour stands at the
/// focus and the first one at both ends, below 0 the first one stands there and the last one at
/// the ends ([MS-ODRAW] 2.3.7.15; the first case measured in PowerPoint 16.114).
fn focused(stops: &[Stop], focus: f64) -> Vec<Stop> {
    let turned: Vec<Stop> = stops
        .iter()
        .rev()
        .map(|(at, colour)| (1.0 - at, colour.clone()))
        .collect();
    let (before, after) = if focus < 0.0 {
        (&turned[..], stops)
    } else {
        (stops, &turned[..])
    };
    let focus = focus.abs();
    let mut placed = Vec::new();
    if focus > 0.0 {
        placed.extend(before.iter().map(|(at, c)| (at * focus, c.clone())));
    }
    if focus < 1.0 {
        // The colour at the focus is there already.
        placed.extend(
            after
                .iter()
                .skip(placed.len().min(1))
                .map(|(at, c)| (focus + at * (1.0 - focus), c.clone())),
        );
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::{Stop, focused};

    fn placed(stops: &[(f64, &str)], focus: f64) -> Vec<(i64, String)> {
        let stops: Vec<Stop> = stops
            .iter()
            .map(|(at, c)| (*at, (*c).to_string()))
            .collect();
        focused(&stops, focus)
            .into_iter()
            .map(|(at, c)| (super::hundredths(at), c))
            .collect()
    }

    fn at(stops: &[(i64, &str)]) -> Vec<(i64, String)> {
        stops
            .iter()
            .map(|(at, c)| (*at, (*c).to_string()))
            .collect()
    }

    #[test]
    fn the_last_colour_stands_at_the_focus() {
        let two = [(0.0, "first"), (1.0, "last")];
        assert_eq!(placed(&two, 1.0), at(&[(0, "first"), (100_000, "last")]));
        assert_eq!(placed(&two, 0.0), at(&[(0, "last"), (100_000, "first")]));
        assert_eq!(
            placed(&two, 0.3),
            at(&[(0, "first"), (30_000, "last"), (100_000, "first")])
        );
    }

    #[test]
    fn below_zero_the_first_colour_stands_there() {
        let two = [(0.0, "first"), (1.0, "last")];
        assert_eq!(
            placed(&two, -0.5),
            at(&[(0, "last"), (50_000, "first"), (100_000, "last")])
        );
        assert_eq!(placed(&two, -1.0), at(&[(0, "last"), (100_000, "first")]));
    }

    #[test]
    fn colours_between_run_to_the_focus_and_back() {
        let three = [(0.0, "a"), (0.2, "b"), (1.0, "c")];
        assert_eq!(
            placed(&three, 0.5),
            at(&[
                (0, "a"),
                (10_000, "b"),
                (50_000, "c"),
                (90_000, "b"),
                (100_000, "a")
            ])
        );
    }
}
