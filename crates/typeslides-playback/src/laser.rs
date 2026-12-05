//! Recorded laser pointer traces (`p14:laserTraceLst` in a slide's extension list, [MS-PPTX]
//! 2.3.1.17 and 2.3.3.7 to 2.3.3.9): where the laser dot stands at a time of the slide's own
//! timeline, so a show recorded with the laser pointer plays it back. A trace's first point says
//! when and where the dot appears, each later point where it moves, and its last point when it
//! disappears; between two points the dot stays where the earlier one put it. Times run from the
//! start of the slide's timeline, after its transition ([`crate::Position::Step`]'s `shown`).
//!
//! Bound: the points the slide states, read once per slide; nothing is kept between slides.

use crate::LONGEST_MS;
use crate::targets::EMU_PER_PX;
use typeslides_model::deck::Deck;

/// One recorded trace: its points as (ms, x, y), x and y in slide px, in time order.
#[derive(Clone, Debug, PartialEq)]
struct Trace(Vec<(f64, f64, f64)>);

/// The laser traces of one slide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaserTraces {
    traces: Vec<Trace>,
}

impl LaserTraces {
    /// The traces of the slide at `index` of `deck`; none for a slide that records none.
    #[must_use]
    pub fn of(deck: &Deck, index: usize) -> Self {
        let Some(list) = deck
            .slides
            .get(index)
            .and_then(|s| s.slide.ext_lst.as_deref())
            .and_then(|l| l.ext.iter().find_map(|e| e.laser_trace_lst.as_deref()))
        else {
            return Self::default();
        };
        let traces = list
            .trace_pt_lst
            .iter()
            .filter_map(|trace| {
                let mut points: Vec<(f64, f64, f64)> = trace
                    .trace_pt
                    .iter()
                    .filter_map(|p| {
                        let t = time_offset(p.t.as_deref()?)?;
                        let x = p.x? as f64 / EMU_PER_PX;
                        let y = p.y? as f64 / EMU_PER_PX;
                        Some((t, x, y))
                    })
                    .collect();
                points.sort_by(|a, b| a.0.total_cmp(&b.0));
                (points.len() >= 2).then_some(Trace(points))
            })
            .collect();
        Self { traces }
    }

    /// Whether the slide records any trace.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.traces.is_empty()
    }

    /// Where the laser dot stands `shown` ms into the slide's timeline, in slide px; `None`
    /// while no trace shows it.
    #[must_use]
    pub fn at(&self, shown: u32) -> Option<(f64, f64)> {
        let now = f64::from(shown);
        self.traces.iter().find_map(|Trace(points)| {
            let (first, last) = (points.first()?, points.last()?);
            if now < first.0 || now >= last.0 {
                return None;
            }
            // The last point only ends the trace; the dot stands at the latest point before.
            let (_, x, y) = points[..points.len() - 1]
                .iter()
                .rev()
                .find(|p| p.0 <= now)?;
            Some((*x, *y))
        })
    }

    /// The next time after `shown` at which the dot appears, moves or disappears; a viewer
    /// draws again only then.
    #[must_use]
    pub fn next_change(&self, shown: u32) -> Option<u32> {
        let now = f64::from(shown);
        self.traces
            .iter()
            .flat_map(|Trace(points)| points.iter().map(|p| p.0))
            .filter(|&t| t > now)
            .min_by(f64::total_cmp)
            .map(|t| t.ceil().min(f64::from(u32::MAX)) as u32)
    }
}

/// An `ST_UniversalTimeOffset` in ms ([MS-PPTX] 2.3.4.6): digits with an optional fraction and
/// unit (`h`, `min`, `s`, `ms`, `µs`, `ns`), milliseconds when none is given. A number too long
/// to hold is not read; a time past [`LONGEST_MS`] is read as that time.
pub(crate) fn time_offset(text: &str) -> Option<f64> {
    let text = text.trim();
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    if number.is_empty() || number.starts_with('.') || number.ends_with('.') {
        return None;
    }
    let value: f64 = number.parse().ok()?;
    let scale = match unit {
        "" | "ms" => 1.0,
        "h" => 3_600_000.0,
        "min" => 60_000.0,
        "s" => 1000.0,
        "µs" => 0.001,
        "ns" => 0.000_001,
        _ => return None,
    };
    let ms = value * scale;
    ms.is_finite().then_some(ms.min(LONGEST_MS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_offset_reads_every_unit_and_defaults_to_ms() {
        assert_eq!(time_offset("48796"), Some(48796.0));
        assert_eq!(time_offset("1.5s"), Some(1500.0));
        assert_eq!(time_offset("2min"), Some(120_000.0));
        assert_eq!(time_offset("1h"), Some(3_600_000.0));
        assert_eq!(time_offset("250ms"), Some(250.0));
        assert_eq!(time_offset("1500µs"), Some(1.5));
        assert_eq!(time_offset("x"), None);
        assert_eq!(time_offset("1.s"), None);
        assert_eq!(time_offset("5 days"), None);
    }

    fn traces() -> LaserTraces {
        // [MS-PPTX]'s example, in px: two traces, each ended by a point at the origin.
        let px = |emu: f64| emu / EMU_PER_PX;
        LaserTraces {
            traces: vec![
                Trace(vec![
                    (48796.0, px(6062662.0), px(3259137.0)),
                    (49796.0, px(6438900.0), px(3179762.0)),
                    (50296.0, 0.0, 0.0),
                ]),
                Trace(vec![
                    (52000.0, px(1196975.0), px(2982912.0)),
                    (55000.0, 0.0, 0.0),
                ]),
            ],
        }
    }

    #[test]
    fn the_dot_shows_from_a_traces_first_point_until_its_last() {
        let t = traces();
        assert_eq!(t.at(48000), None);
        let first = t.at(48796).expect("shown");
        assert!((first.0 - 6062662.0 / EMU_PER_PX).abs() < 1e-9);
        // Between points the dot stays at the earlier one.
        assert_eq!(t.at(49500), Some(first));
        let moved = t.at(49796).expect("shown");
        assert!((moved.0 - 6438900.0 / EMU_PER_PX).abs() < 1e-9);
        assert_eq!(t.at(50296), None);
        assert_eq!(t.at(51000), None);
        assert!(t.at(54999).is_some());
        assert_eq!(t.at(55000), None);
    }

    #[test]
    fn a_viewer_wakes_at_each_point() {
        let t = traces();
        assert_eq!(t.next_change(0), Some(48796));
        assert_eq!(t.next_change(48796), Some(49796));
        assert_eq!(t.next_change(50296), Some(52000));
        assert_eq!(t.next_change(55000), None);
    }
}
