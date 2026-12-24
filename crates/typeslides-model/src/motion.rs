//! The path a motion effect moves its target along (`p:animMotion@path`): commands with their
//! numbers, each point in shares of the slide's width and height.
//!
//! The commands are `M` (go to a point), `L` (a line), `C` (a cubic curve), `Z` (back to the last
//! point gone to) and `E` (the end). A lower-case command counts its points from the point before
//! it, and a command stands for the numbers after it until the next one. PowerPoint writes an open
//! path with `E` at its end and a closed one with `Z`.

use std::fmt;

/// PowerPoint's own line down, the path of an effect that states none.
pub const LINE_DOWN: &str = "M 0 0 L 0 0.25 E";

/// A point of a path, in shares of the slide's width and height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PathPoint {
    pub x: f64,
    pub y: f64,
}

/// One step of a path, its points counted from the place the target stands at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathStep {
    /// Goes to a point.
    Start(PathPoint),
    Line(PathPoint),
    /// A cubic curve: its two control points and its end.
    Curve([PathPoint; 3]),
    /// A line back to the last start.
    Close,
}

impl PathPoint {
    fn move_by(&mut self, by: PathPoint) {
        self.x += by.x;
        self.y += by.y;
    }
}

impl PathStep {
    /// The point it ends in; none for one that closes the path.
    #[must_use]
    pub fn end(&self) -> Option<PathPoint> {
        match self {
            PathStep::Start(p) | PathStep::Line(p) | PathStep::Curve([_, _, p]) => Some(*p),
            PathStep::Close => None,
        }
    }
}

/// Why a path does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathError {
    /// A word that is neither a command nor a number.
    Unknown(String),
    /// A command with fewer numbers than it takes.
    Short(char),
    /// A path with no step.
    Empty,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PathError::Unknown(word) => {
                write!(
                    f,
                    "{word} is neither a number nor one of M, L, C, Z and E, each standing alone"
                )
            }
            PathError::Short(command) => write!(f, "{command} is short of its numbers"),
            PathError::Empty => write!(f, "it holds no step"),
        }
    }
}

/// A path read into its steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MotionPath {
    pub steps: Vec<PathStep>,
}

impl MotionPath {
    /// Reads `path`.
    ///
    /// # Errors
    ///
    /// When a word of it is no command and no number, a command is short of its numbers, or it
    /// holds no step.
    pub fn parse(path: &str) -> Result<Self, PathError> {
        let mut words = path
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|w| !w.is_empty())
            .peekable();
        let mut steps = Vec::new();
        let mut at = PathPoint::default();
        let mut start = at;
        let mut command = 'M';
        while let Some(&word) = words.peek() {
            if word.starts_with(|c: char| c.is_ascii_alphabetic()) {
                let mut letters = word.chars();
                command = match (letters.next(), letters.next()) {
                    (
                        Some(c @ ('M' | 'L' | 'C' | 'Z' | 'E' | 'm' | 'l' | 'c' | 'z' | 'e')),
                        None,
                    ) => c,
                    _ => return Err(PathError::Unknown(word.to_owned())),
                };
                words.next();
                match command.to_ascii_uppercase() {
                    'Z' => {
                        steps.push(PathStep::Close);
                        at = start;
                        continue;
                    }
                    'E' => break,
                    _ => {}
                }
            }
            let base = match command.is_ascii_lowercase() {
                true => at,
                false => PathPoint::default(),
            };
            let mut number = || -> Result<f64, PathError> {
                let word = *words.peek().ok_or(PathError::Short(command))?;
                if word.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    return Err(PathError::Short(command));
                }
                let number = word
                    .parse()
                    .ok()
                    .filter(|n: &f64| n.is_finite())
                    .ok_or_else(|| PathError::Unknown(word.to_owned()))?;
                words.next();
                Ok(number)
            };
            let mut point = || -> Result<PathPoint, PathError> {
                Ok(PathPoint {
                    x: base.x + number()?,
                    y: base.y + number()?,
                })
            };
            match command.to_ascii_uppercase() {
                'M' => {
                    at = point()?;
                    start = at;
                    steps.push(PathStep::Start(at));
                }
                'L' => {
                    at = point()?;
                    steps.push(PathStep::Line(at));
                }
                'C' => {
                    let curve = [point()?, point()?, point()?];
                    at = curve[2];
                    steps.push(PathStep::Curve(curve));
                }
                // A number after a command that takes none.
                _ => return Err(PathError::Unknown(word.to_owned())),
            }
        }
        match steps.is_empty() {
            true => Err(PathError::Empty),
            false => Ok(MotionPath { steps }),
        }
    }

    /// Whether the path comes back to where it starts by its last step.
    #[must_use]
    pub fn closed(&self) -> bool {
        self.steps.last() == Some(&PathStep::Close)
    }

    /// The steps that reach the points the path goes through, in order: every step but the ones
    /// that close it, and but one that comes back to its start right before it is closed, whose
    /// point the start is.
    #[must_use]
    pub fn reached_by(&self) -> Vec<usize> {
        let mut start = PathPoint::default();
        let mut reached = Vec::new();
        for (i, step) in self.steps.iter().enumerate() {
            let Some(end) = step.end() else {
                continue;
            };
            if let PathStep::Start(p) = step {
                start = *p;
            } else if end == start && self.steps.get(i + 1) == Some(&PathStep::Close) {
                continue;
            }
            reached.push(i);
        }
        reached
    }

    /// The points the path goes through, in order.
    #[must_use]
    pub fn points(&self) -> Vec<PathPoint> {
        let reached = self.reached_by().into_iter();
        reached.filter_map(|i| self.steps[i].end()).collect()
    }

    /// The path with its point `point` at `to`: the curves that meet in it keep their bend there.
    /// The same path for a point it does not have.
    #[must_use]
    pub fn with_point(&self, point: usize, to: PathPoint) -> Self {
        let mut out = self.clone();
        let Some((i, from)) = self
            .reached_by()
            .get(point)
            .and_then(|i| Some((*i, self.steps[*i].end()?)))
        else {
            return out;
        };
        let by = PathPoint {
            x: to.x - from.x,
            y: to.y - from.y,
        };
        out.lead_to(i, to, by);
        if matches!(self.steps[i], PathStep::Start(_)) {
            // A step that comes back here before the path is closed ends in the same point.
            let own = self.steps[i + 1..]
                .iter()
                .take_while(|step| !matches!(step, PathStep::Start(_)));
            let close = own
                .enumerate()
                .find(|(_, step)| **step == PathStep::Close)
                .map(|(at, _)| i + 1 + at);
            if let Some(back) = close.map(|close| close - 1).filter(|back| *back > i)
                && self.steps[back].end() == Some(from)
            {
                out.lead_to(back, to, by);
            }
        }
        if let Some(PathStep::Curve([away, _, _])) = out.steps.get_mut(i + 1) {
            away.move_by(by);
        }
        out
    }

    /// Ends the step `i` at `to`, which lies `by` from where it ended.
    fn lead_to(&mut self, i: usize, to: PathPoint, by: PathPoint) {
        match &mut self.steps[i] {
            PathStep::Start(p) | PathStep::Line(p) => *p = to,
            PathStep::Curve([_, near, end]) => {
                near.move_by(by);
                *end = to;
            }
            PathStep::Close => {}
        }
    }
}

/// The path in absolute commands, as PowerPoint writes one.
impl fmt::Display for MotionPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Takes the sign off a zero, which PowerPoint writes without one.
        let write =
            |f: &mut fmt::Formatter<'_>, p: &PathPoint| write!(f, " {} {}", p.x + 0.0, p.y + 0.0);
        for (i, step) in self.steps.iter().enumerate() {
            if i > 0 {
                f.write_str(" ")?;
            }
            match step {
                PathStep::Start(p) => {
                    f.write_str("M")?;
                    write(f, p)?;
                }
                PathStep::Line(p) => {
                    f.write_str("L")?;
                    write(f, p)?;
                }
                PathStep::Curve(points) => {
                    f.write_str("C")?;
                    points.iter().try_for_each(|p| write(f, p))?;
                }
                PathStep::Close => f.write_str("Z")?,
            }
        }
        match self.closed() {
            true => Ok(()),
            false => f.write_str(" E"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> PathPoint {
        PathPoint { x, y }
    }

    #[test]
    fn a_path_reads_into_its_steps_and_writes_back() {
        for path in [
            "M 0 0 L 0.25 0 E",
            "M 0 0 L 0.067 0.04 C 0.081 0.049 0.102 0.054 0.124 0.054 L 0.25 0 E",
            "M 0 0 C 0.069 0 0.125 0.056 0.125 0.125 Z",
        ] {
            let read = MotionPath::parse(path).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(read.to_string(), path);
        }
    }

    #[test]
    fn lower_case_commands_count_from_the_point_before() {
        let read = MotionPath::parse("m 0.1 0 l 0.1,0 0 0.1 z l 0.5 0").expect("reads");
        assert_eq!(
            read.steps,
            [
                PathStep::Start(at(0.1, 0.0)),
                PathStep::Line(at(0.2, 0.0)),
                PathStep::Line(at(0.2, 0.1)),
                PathStep::Close,
                PathStep::Line(at(0.6, 0.0)),
            ]
        );
    }

    #[test]
    fn a_number_may_state_its_exponent_and_what_follows_the_end_is_left_out() {
        let read = MotionPath::parse("M 0 -2.5E-6 L 1e-1 0 E L 1 1").expect("reads");
        assert_eq!(
            read.steps,
            [
                PathStep::Start(at(0.0, -0.000_002_5)),
                PathStep::Line(at(0.1, 0.0)),
            ]
        );
    }

    #[test]
    fn a_path_that_does_not_read_says_why() {
        for (path, why) in [
            ("", PathError::Empty),
            ("E", PathError::Empty),
            ("M 0 0 Q 1 1", PathError::Unknown("Q".into())),
            ("M 0 0 L0.25 0", PathError::Unknown("L0.25".into())),
            ("M 0 0 L 0.25 x", PathError::Short('L')),
            ("M 0 0 L 0.25", PathError::Short('L')),
            ("M 0 0 L 0.25 L 1 1", PathError::Short('L')),
            ("M 0 0 L 0.2.5 0", PathError::Unknown("0.2.5".into())),
            ("M 0 0 Z 1 1", PathError::Unknown("1".into())),
        ] {
            assert_eq!(MotionPath::parse(path), Err(why), "{path}");
        }
    }

    #[test]
    fn a_point_moves_with_the_bend_of_the_curves_that_meet_in_it() {
        let read = MotionPath::parse("M 0 0 C 0.1 0 0.2 0.1 0.3 0.1 C 0.4 0.1 0.5 0 0.6 0 E");
        let path = read.expect("reads");
        assert_eq!(path.points(), [at(0.0, 0.0), at(0.3, 0.1), at(0.6, 0.0)]);
        let moved = path.with_point(1, at(0.3, 0.6));
        let bends = [
            PathStep::Start(at(0.0, 0.0)),
            PathStep::Curve([at(0.1, 0.0), at(0.2, 0.6), at(0.3, 0.6)]),
            PathStep::Curve([at(0.4, 0.6), at(0.5, 0.0), at(0.6, 0.0)]),
        ];
        assert_eq!(moved.steps, bends);
        assert_eq!(path.with_point(3, at(1.0, 1.0)), path);
    }

    #[test]
    fn a_closed_path_starts_and_ends_in_one_point() {
        let path = MotionPath::parse("M 0 0 L 0.1 0 L 0.1 0.1 L 0 0 Z").expect("reads");
        assert_eq!(path.points(), [at(0.0, 0.0), at(0.1, 0.0), at(0.1, 0.1)]);
        let moved = path.with_point(0, at(0.5, 0.5)).to_string();
        assert_eq!(moved, "M 0.5 0.5 L 0.1 0 L 0.1 0.1 L 0.5 0.5 Z");
    }
}
