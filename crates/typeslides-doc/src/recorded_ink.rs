//! The strokes drawn while a recording was made, written as PowerPoint 16.114 saves them
//! (`docs/design/playback.md` 「녹음한 잉크」): an ink action file (`iact:actions`) whose `add`
//! actions each hold one stroke and the ms from the slide's start it was drawn at, its points in
//! the slide's own space at 1000 units a centimetre, each with the ms from the stroke's start it
//! was drawn at (the `T` channel), and the box around the strokes the content part is placed at.

use typecore_model::ink::{EMU_PER_INK_UNIT, InkTrace, TimedTrace, write_timed_inkml};

/// One stroke drawn while recording: the ms from the slide's start it was drawn at and its
/// points in the slide's EMU.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedStroke {
    pub at_ms: u32,
    pub trace: InkTrace,
    /// The ms from `at_ms` each point was drawn at, as many as the points and none before the one
    /// before it. Empty for a stroke drawn whole at its start.
    pub times: Vec<u32>,
}

const IACT: &str = "http://schemas.microsoft.com/office/powerpoint/2014/inkAction";
const INKML: &str = "http://www.w3.org/2003/InkML";

/// `strokes` as an ink action file: the InkML definitions of their brushes, then an `add`
/// action a stroke, in the order given. `None` for no stroke.
#[must_use]
pub fn ink_actions(strokes: &[RecordedStroke]) -> Option<Vec<u8>> {
    if strokes.is_empty() {
        return None;
    }
    // The InkML writer writes the definitions and the traces; a recording states the time each
    // stroke starts at on its action, so the traces carry none.
    let traces: Vec<TimedTrace> = strokes
        .iter()
        .map(|s| TimedTrace {
            trace: InkTrace {
                at: None,
                ..s.trace.clone()
            },
            times: s.times.clone(),
        })
        .collect();
    let inkml = write_timed_inkml(&traces);
    let definitions = inkml
        .split_once("<inkml:definitions>")
        .and_then(|(_, rest)| rest.split_once("</inkml:definitions>"))?;
    let mut out = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<iact:actions xmlns:iact="{IACT}" lengthUnit="cm" timeUnit="ms"><inkml:definitions xmlns:inkml="{INKML}">{}</inkml:definitions>"#,
        definitions.0
    );
    let mut rest = definitions.1;
    for (i, stroke) in strokes.iter().enumerate() {
        let (_, after) = rest.split_once("<inkml:trace ")?;
        let (trace, after) = after.split_once("</inkml:trace>")?;
        rest = after;
        out.push_str(&format!(
            r#"<iact:action type="add" startTime="{}"><iact:property name="dataType"/><iact:actionData xml:id="d{i}"><inkml:trace xmlns:inkml="{INKML}" xml:id="stk{i}" {trace}</inkml:trace></iact:actionData></iact:action>"#,
            stroke.at_ms
        ));
    }
    out.push_str("</iact:actions>");
    Some(out.into_bytes())
}

/// The box around every point of `strokes`, in the slide's EMU, at the unit the file writes
/// (x, y, width, height); an axis the points do not spread along is one unit. `None` for no
/// point.
#[must_use]
pub fn ink_frame(strokes: &[RecordedStroke]) -> Option<(i64, i64, i64, i64)> {
    let unit = EMU_PER_INK_UNIT;
    // Whole units of the file, far within i64.
    #[allow(clippy::cast_possible_truncation)]
    let at = |v: f64| ((v / unit).round() * unit) as i64;
    let points = strokes.iter().flat_map(|s| &s.trace.points);
    let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for p in points {
        let (x, y) = (at(p.x), at(p.y));
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    if x0 > x1 {
        return None;
    }
    // Whole units, as above.
    #[allow(clippy::cast_possible_truncation)]
    let one = unit as i64;
    Some((x0, y0, (x1 - x0).max(one), (y1 - y0).max(one)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use typecore_model::ink::{InkBrush, InkPoint};

    fn stroke(at_ms: u32, points: &[(f64, f64)]) -> RecordedStroke {
        RecordedStroke {
            at_ms,
            trace: InkTrace {
                points: points
                    .iter()
                    .map(|(x, y)| InkPoint {
                        x: *x,
                        y: *y,
                        pressure: None,
                    })
                    .collect(),
                at: None,
                brush: InkBrush::default(),
            },
            times: Vec::new(),
        }
    }

    #[test]
    fn each_stroke_is_an_add_action_at_its_time() {
        let strokes = [
            stroke(2643, &[(360_000.0, 720_000.0), (720_000.0, 1_080_000.0)]),
            stroke(4000, &[(36_000.0, 36_000.0)]),
        ];
        let file = String::from_utf8(ink_actions(&strokes).unwrap()).unwrap();
        assert!(file.contains(r#"<iact:actions xmlns:iact="http://schemas.microsoft.com/office/powerpoint/2014/inkAction" lengthUnit="cm" timeUnit="ms">"#), "{file}");
        assert!(file.contains(r##"<iact:action type="add" startTime="2643"><iact:property name="dataType"/><iact:actionData xml:id="d0"><inkml:trace xmlns:inkml="http://www.w3.org/2003/InkML" xml:id="stk0" contextRef="#ctx0" brushRef="#br0">1000 2000,2000 3000</inkml:trace>"##), "{file}");
        assert!(file.contains(r#"startTime="4000""#), "{file}");
        assert!(!file.contains("timeOffset"), "{file}");
        assert_eq!(
            ink_frame(&strokes),
            Some((36_000, 36_000, 684_000, 1_044_000))
        );
        assert_eq!(ink_actions(&[]), None);
    }

    #[test]
    fn a_strokes_points_carry_the_times_they_were_drawn_at() {
        let strokes = [
            RecordedStroke {
                times: vec![0, 320],
                ..stroke(2643, &[(360_000.0, 720_000.0), (720_000.0, 1_080_000.0)])
            },
            stroke(4000, &[(36_000.0, 36_000.0)]),
        ];
        let file = String::from_utf8(ink_actions(&strokes).unwrap()).unwrap();
        assert!(
            file.contains(
                r#"<inkml:channel name="T" type="integer" max="2.14748E9" units="dev"/>"#
            ),
            "{file}"
        );
        assert!(
            file.contains(r##"brushRef="#br0">1000 2000 0,2000 3000 320</inkml:trace>"##),
            "{file}"
        );
        assert!(
            file.contains(r##"brushRef="#br0">100 100 0</inkml:trace>"##),
            "a stroke without times is drawn at its start: {file}"
        );
    }
}
