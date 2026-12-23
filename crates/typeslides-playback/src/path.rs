//! Motion paths (`p:animMotion@path`): the commands `M`, `L`, `C`, `Z` and `E` (and their
//! lower-case forms, relative to the point before), in fractions of the slide, curves
//! flattened into points, and the point a progress along the path reaches.

use crate::timeline::Pair;

/// How many straight pieces a cubic is cut into: a path PowerPoint draws spans the slide at
/// most, and 32 pieces keep a quarter circle within a thousandth of the slide of its curve.
const CUBIC_PIECES: usize = 32;

/// The points of `path`, curves flattened; `None` when it does not read.
pub(crate) fn motion_points(path: &str) -> Option<Vec<Pair>> {
    let mut words = path
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty())
        .peekable();
    let mut points = Vec::new();
    let mut at = Pair { x: 0.0, y: 0.0 };
    let mut start = at;
    let mut command = 'M';
    let number = |w: Option<&str>| w?.parse::<f64>().ok();
    while let Some(&word) = words.peek() {
        if let Some(c) = word.chars().next().filter(|c| c.is_ascii_alphabetic()) {
            command = c;
            words.next();
            if word.len() > 1 {
                return None;
            }
            match command {
                'Z' | 'z' => {
                    points.push(start);
                    at = start;
                    continue;
                }
                'E' | 'e' => break,
                _ => {}
            }
        }
        let relative = command.is_ascii_lowercase();
        let base = if relative {
            at
        } else {
            Pair { x: 0.0, y: 0.0 }
        };
        let pair = |words: &mut std::iter::Peekable<_>| -> Option<Pair> {
            let x = number(words.next())?;
            let y = number(words.next())?;
            Some(Pair {
                x: base.x + x,
                y: base.y + y,
            })
        };
        match command.to_ascii_uppercase() {
            'M' => {
                at = pair(&mut words)?;
                start = at;
                points.push(at);
            }
            'L' => {
                at = pair(&mut words)?;
                points.push(at);
            }
            'C' => {
                let (c1, c2, end) = (pair(&mut words)?, pair(&mut words)?, pair(&mut words)?);
                if points.is_empty() {
                    points.push(at);
                }
                for i in 1..=CUBIC_PIECES {
                    let t = i as f64 / CUBIC_PIECES as f64;
                    let u = 1.0 - t;
                    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    points.push(Pair {
                        x: a * at.x + b * c1.x + c * c2.x + d * end.x,
                        y: a * at.y + b * c1.y + c * c2.y + d * end.y,
                    });
                }
                at = end;
            }
            _ => return None,
        }
    }
    (!points.is_empty()).then_some(points)
}

/// The point `progress` (at most 1) of the way along `points` by length, the path's x measured
/// in units of `width` and its y of `height`. Below 0, where a play is taken back before its start,
/// the path's first stretch goes on straight.
pub(crate) fn along(points: &[Pair], progress: f64, width: f64, height: f64) -> Pair {
    let Some(&first) = points.first() else {
        return Pair { x: 0.0, y: 0.0 };
    };
    let piece = |a: Pair, b: Pair| libm::hypot((b.x - a.x) * width, (b.y - a.y) * height);
    let total: f64 = points.windows(2).map(|w| piece(w[0], w[1])).sum();
    if total <= 0.0 {
        return first;
    }
    let mut left = progress.min(1.0) * total;
    for w in points.windows(2) {
        let len = piece(w[0], w[1]);
        if left <= len && len > 0.0 {
            let t = left / len;
            return Pair {
                x: w[0].x + (w[1].x - w[0].x) * t,
                y: w[0].y + (w[1].y - w[0].y) * t,
            };
        }
        left -= len;
    }
    *points.last().unwrap_or(&first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reads_and_is_followed_by_length() {
        let points = motion_points("M 0 0 L 0.25 0 E").expect("reads");
        assert_eq!(points.len(), 2);
        let half = along(&points, 0.5, 1280.0, 720.0);
        assert!((half.x - 0.125).abs() < 1e-12 && half.y == 0.0);
    }

    #[test]
    fn relative_commands_curves_and_closes_read() {
        let points = motion_points("m 0 0 l 0.1 0 l 0 0.1 z").expect("reads");
        assert_eq!(points.last(), points.first());
        let curve = motion_points("M 0 0 C 0 0.1 0.1 0.1 0.1 0 E").expect("reads");
        assert_eq!(curve.len(), CUBIC_PIECES + 1);
        assert!((curve[CUBIC_PIECES].x - 0.1).abs() < 1e-12);
        assert!(motion_points("M 0 L 1 1").is_none());
        assert!(motion_points("Q 0 0").is_none());
    }

    #[test]
    fn length_counts_the_slide_aspect() {
        // Across then down: by width 2 and height 1 the across piece is two thirds of it.
        let points = motion_points("M 0 0 L 1 0 L 1 1").expect("reads");
        let at = along(&points, 2.0 / 3.0, 2.0, 1.0);
        assert!((at.x - 1.0).abs() < 1e-12 && at.y.abs() < 1e-12);
    }

    #[test]
    fn a_play_taken_back_before_its_start_goes_on_straight() {
        let points = motion_points("M 0 0 L 0.5 0 L 0.5 0.5").expect("reads");
        let at = along(&points, -0.25, 1.0, 1.0);
        assert!((at.x + 0.25).abs() < 1e-12 && at.y.abs() < 1e-12);
    }
}
