//! The playback mode (`docs/design/playback.md`, 「기준 렌더의 형식」): a deck saved as a movie
//! by the local `PowerPoint`, the movie's frames read into the slides, click steps and
//! transitions they show, and a sparse set of them written as the playback VRT's references.
//!
//! The deck comes with a plan (`testing/vrt/playback/make_deck.py` writes it): each slide's
//! flat background, the length of each click step and of the transition into it. The plan
//! names what the movie should hold; when each change happens is measured from the movie:
//!
//! - Each frame is reduced to a thumbnail of 8 by 8 pixel means, which lowers the movie's
//!   compression noise to [`STILL`] levels between frames that show one state.
//! - A run of at least [`MIN_RUN`] frames each within [`STILL`] of the one before is a still
//!   state; runs up to [`BLIP_FRAMES`] frames apart whose gap stays within [`BLIP`] of them are one. The plan's
//!   steps and transitions are the changes between still states, in order, and each still
//!   state's slide is read from its background at (8, 8).
//! - A change's first frame is the first one past [`DETECT`] levels from the still state before
//!   it, its last the last one past [`DETECT`] from the state after it. An eased change stays
//!   below that at both ends, a click step for as long at the one as at the other: its start is
//!   half a frame before its first frame, less half of what it shows short of its length. A
//!   transition may take longer to show at one end than at the other (a card that turns is seen
//!   late, one that settles is still early), so the plan names it and [`Spans`] holds the part of
//!   its length it shows, by which both its first and its last frame place it.
//!
//! A frame's time is its presentation time in the movie's time base; a frame within a step is
//! named by its time from the step's start and one within a transition by its time from the
//! transition's start, both in whole ms.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::io::{BufReader, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::deck::sha256_file;
use crate::powerpoint::{CONTAINER_FOLDER, move_file};
use crate::report;

/// The movie export the probe settled: `run.sh` holds the lock for the one deck.
const EXPORT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../powerpoint-probes/playback/run.sh"
);
/// The decoding of `PowerPoint`'s untagged BT.709 limited-range movie.
pub const DECODE: &str = "scale=in_color_matrix=bt709:in_range=tv";
/// The side of a thumbnail cell, in movie pixels.
const CELL: usize = 8;
/// The most a thumbnail cell changes between two frames of one state.
pub const STILL: u8 = 2;
/// The fewest frames a still state lasts.
pub const MIN_RUN: usize = 4;
/// The most a frame between two still runs differs from them for the runs to be one.
pub const BLIP: u8 = 6;
/// The most frames between two still runs that are one: the movie's encoder refreshes a
/// still picture now and then, moving thumbnail cells 3 or 4 levels for up to 6 frames
/// (`PowerPoint` 16.114's movies of the playback-graphics charts).
pub const BLIP_FRAMES: usize = 12;
/// How far a thumbnail cell is from a still state when a change is seen.
pub const DETECT: u8 = 4;
/// How far a background pixel may be from the plan's colour.
const BACKGROUND: u8 = 40;

/// The part of its length each transition of the playback cases shows, measured from
/// `PowerPoint` 16.114's movie of `testing/powerpoint-probes/transition-times`, whose slides
/// time the transitions between them.
const MEASURED_SPANS: &str = include_str!("../transition-spans.json");

/// The part of its length a transition shows, by the name a plan gives it: the shares of the
/// length at which the frame is first past [`DETECT`] levels from the slide before the
/// transition and last past it from the slide after.
#[derive(Debug, Clone, PartialEq)]
pub struct Spans(BTreeMap<String, [f64; 2]>);

impl Spans {
    /// The spans `text` holds: `{"<name>": [<first>, <last>]}`.
    pub fn read(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| format!("spans: {e}"))?;
        value
            .as_object()
            .ok_or("spans: not an object")?
            .iter()
            .map(|(name, span)| {
                let share = |i: usize| span[i].as_f64().filter(|v| (0.0..=1.0).contains(v));
                match (share(0), share(1)) {
                    (Some(first), Some(last)) if first < last => Ok((name.clone(), [first, last])),
                    _ => Err(format!("spans: {name}: {span}")),
                }
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// The measured spans.
    pub fn measured() -> Result<Self, String> {
        Self::read(MEASURED_SPANS)
    }

    /// The span of the transition `name`.
    pub fn of(&self, name: &str) -> Result<[f64; 2], String> {
        self.0.get(name).copied().ok_or_else(|| {
            format!(
                "no span is measured for the transition {name} \
                 (testing/powerpoint-probes/transition-times)"
            )
        })
    }
}

/// One slide of the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedSlide {
    pub name: String,
    pub background: [u8; 3],
    /// Each click step's length, in ms.
    pub steps: Vec<u32>,
    /// The transition into the slide's length, in ms; `None` for none.
    pub transition_ms: Option<u32>,
    /// The transition's name, by which its [`Spans`] entry is found; `None` for one a name does
    /// not tell (`p:random`), which is placed as a click step is.
    pub transition: Option<String>,
    /// How long the slide stays after its transition (`length_ms`), in ms, when its `advTm` is
    /// not its steps and their gaps: a slide whose clicks a `TIMING` tag records at its own times.
    pub length_ms: Option<u32>,
    /// When each step starts (`starts`), in ms into a slide that comes in at once, where what a step
    /// shows does not tell: one that rests on its way, or ends before its time.
    pub starts: Option<Vec<u32>>,
}

/// The plan `text` holds.
pub fn read_plan(text: &str) -> Result<Vec<PlannedSlide>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("plan: {e}"))?;
    let slides = value["slides"].as_array().ok_or("plan: no slides")?;
    slides
        .iter()
        .map(|s| {
            let hex = s["background"]
                .as_str()
                .ok_or("plan: a slide with no background")?;
            let byte = |i: usize| {
                u8::from_str_radix(hex.get(i..i + 2).unwrap_or(""), 16)
                    .map_err(|_| format!("plan: background {hex}"))
            };
            Ok(PlannedSlide {
                name: s["name"].as_str().unwrap_or_default().to_owned(),
                background: [byte(0)?, byte(2)?, byte(4)?],
                steps: s["steps"]
                    .as_array()
                    .ok_or("plan: a slide with no steps")?
                    .iter()
                    .map(|v| {
                        v.as_u64()
                            .and_then(|v| u32::try_from(v).ok())
                            .ok_or("plan: a step length")
                    })
                    .collect::<Result<_, _>>()?,
                transition_ms: s["transition_ms"]
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok()),
                transition: s["transition"].as_str().map(str::to_owned),
                length_ms: s["length_ms"].as_u64().and_then(|v| u32::try_from(v).ok()),
                starts: planned_starts(s)?,
            })
        })
        .collect()
}

/// When the steps of the plan's slide `s` start, one for each of them.
fn planned_starts(s: &Value) -> Result<Option<Vec<u32>>, String> {
    let Some(starts) = s["starts"].as_array() else {
        return Ok(None);
    };
    let starts: Option<Vec<u32>> = starts
        .iter()
        .map(|v| v.as_u64().and_then(|v| u32::try_from(v).ok()))
        .collect();
    let steps = s["steps"].as_array().map_or(0, Vec::len);
    match starts {
        Some(starts) if starts.len() == steps && s["transition_ms"].is_null() => Ok(Some(starts)),
        _ => Err("plan: a start for each step of a slide without a transition".into()),
    }
}

/// The gap the plan's slides hold around each click step (`gap_ms`), in ms: each slide stays
/// for its steps and a gap before each and after the last.
pub fn read_gap_ms(text: &str) -> Result<u32, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("plan: {e}"))?;
    value["gap_ms"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| "plan: no gap_ms".to_owned())
}

/// How long a movie of `plan` plays, in ms: each slide's transition (the first slide's from
/// black at the movie's start), then its own length or its steps and the gaps around them
/// (`testing/vrt/playback/make_deck.py` sets each slide's `advTm` so).
pub fn planned_length_ms(plan: &[PlannedSlide], gap_ms: u32) -> u64 {
    plan.iter()
        .map(|slide| {
            let transition = u64::from(slide.transition_ms.unwrap_or(0));
            if let Some(length) = slide.length_ms {
                return transition + u64::from(length);
            }
            let steps: u64 = slide.steps.iter().map(|&k| u64::from(k)).sum();
            let gaps = u64::try_from(slide.steps.len() + 1).unwrap_or(u64::MAX) * u64::from(gap_ms);
            transition + steps + gaps
        })
        .sum()
}

/// How far a movie's length may be from [`planned_length_ms`]: [`LENGTH_SLACK_MS`] and a tenth
/// of the planned length. `PowerPoint` 16.114's movies of the playback cases ran 0.2 to 2.0 s
/// longer than planned (playback-authoring, 42.8 s planned, the most), while two cases with as
/// many slides differ by 30 s or more.
pub const LENGTH_SLACK_MS: u64 = 1000;

/// The job folder's file name for the copy of `deck` exported by process `pid`: the case (the
/// deck's folder) and the deck's own name, then the pid, so no two exports, of two cases or of
/// two runs, give `PowerPoint` two presentations of one name.
pub fn job_deck_name(deck: &Path, pid: u32) -> String {
    let part = |p: Option<&OsStr>| {
        p.map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '-'
                }
            })
            .collect::<String>()
    };
    let case = part(deck.parent().and_then(Path::file_name));
    let stem = part(deck.file_stem());
    let mut name = String::new();
    for piece in [case.as_str(), stem.as_str()] {
        if !piece.is_empty() {
            name.push_str(piece);
            name.push('-');
        }
    }
    format!("{name}{pid}.pptx")
}

/// A decoded movie's frames, reduced.
pub struct Frames {
    pub width: usize,
    pub height: usize,
    /// Ticks per second of the presentation times.
    pub ticks_per_second: u64,
    pub pts: Vec<i64>,
    pub corner: Vec<[u8; 3]>,
    pub thumbs: Vec<Vec<u8>>,
}

/// What the movie shows between two still states.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// The slide (1-based) the change is on: the step's, or the one the transition goes into.
    pub slide: usize,
    /// The click step (1-based), or `None` for the transition into the slide.
    pub step: Option<usize>,
    /// The planned length, in ms.
    pub length: u32,
    /// The first and last frame showing it.
    pub first: usize,
    pub last: usize,
    /// Its start, in half ticks (two to a tick), so it can sit half a frame before one.
    pub start: i64,
}

/// A still state between changes: its frames, its slide, and the step it shows (0 before the
/// slide's first click).
#[derive(Debug, Clone, PartialEq)]
pub struct Still {
    pub first: usize,
    pub last: usize,
    pub slide: usize,
    pub step: usize,
}

/// The changes and still states of a movie of `plan`.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    pub changes: Vec<Change>,
    pub stills: Vec<Still>,
}

fn largest_difference(a: &[u8], b: &[u8]) -> u8 {
    a.iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0)
}

/// The runs of still frames: at least [`MIN_RUN`] frames each within `still` of the one
/// before, runs a blip apart merged.
fn still_runs(frames: &Frames, still: u8) -> Vec<(usize, usize)> {
    let n = frames.thumbs.len();
    let quiet: Vec<bool> = (0..n)
        .map(|i| i == 0 || largest_difference(&frames.thumbs[i], &frames.thumbs[i - 1]) <= still)
        .collect();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < n {
        if !quiet[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < n && quiet[i] {
            i += 1;
        }
        if i - start >= MIN_RUN {
            runs.push((start, i - 1));
        }
    }
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for run in runs {
        if let Some(last) = merged.last_mut() {
            let gap = (last.1 + 1)..run.0;
            let anchor = &frames.thumbs[last.1];
            if run.0 - last.1 <= BLIP_FRAMES
                && gap
                    .clone()
                    .all(|g| largest_difference(&frames.thumbs[g], anchor) <= BLIP)
                && largest_difference(&frames.thumbs[run.0], anchor) <= BLIP
            {
                last.1 = run.1;
                continue;
            }
        }
        merged.push(run);
    }
    merged
}

/// Whether `plan`'s movie opens on black: its first slide has a transition, which `PowerPoint`
/// 16.114's movie plays from black.
fn opens_on_black(plan: &[PlannedSlide]) -> bool {
    plan.first().is_some_and(|s| s.transition_ms.is_some())
}

/// Whether the colour `c` is black, as the background test reads one.
fn is_black(c: [u8; 3]) -> bool {
    c.iter().all(|&v| v <= BACKGROUND)
}

/// The slide of `plan`, counted from 1, whose background is `c`.
fn slide_of(plan: &[PlannedSlide], c: [u8; 3]) -> Option<usize> {
    plan.iter()
        .position(|s| (0..3).all(|j| c[j].abs_diff(s.background[j]) <= BACKGROUND))
        .map(|p| p + 1)
}

/// The still states of `frames`, with the black the movie of a plan that opens on black starts
/// from as the first, however few frames show it. Black past the first state is part of a
/// transition (a cut through black holds it), where no slide of the plan is black.
fn plan_stills(frames: &Frames, plan: &[PlannedSlide], still: u8) -> Vec<(usize, usize)> {
    let mut runs = still_runs(frames, still);
    let mut later = false;
    runs.retain(|&(a, b)| {
        let corner = frames.corner[a.midpoint(b)];
        let held = later && is_black(corner) && slide_of(plan, corner).is_none();
        later = true;
        !held
    });
    let starts_black = frames.corner.first().is_some_and(|&c| is_black(c));
    if opens_on_black(plan) && starts_black && runs.first().is_none_or(|r| r.0 > 0) {
        runs.insert(0, (0, 0));
    }
    runs
}

/// The movie's still states and changes, matched with `plan`.
pub fn read_timeline(frames: &Frames, plan: &[PlannedSlide]) -> Result<Timeline, String> {
    read_timeline_within(frames, plan, STILL, &Spans::measured()?)
}

/// The still threshold a plan states (`"still"`), for a deck whose text keeps the movie's
/// compression noise above [`STILL`] on still frames; [`STILL`] where it states none.
pub fn plan_still(text: &str) -> Result<u8, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("plan: {e}"))?;
    match value.get("still") {
        None => Ok(STILL),
        Some(v) => v
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or_else(|| "plan: a still threshold".to_owned()),
    }
}

/// The start of a change of `length` that shows from `before` to `after`, all in half ticks: by
/// the `span` of its length it shows, or where it stays unseen as long at one end as at the other.
fn start_of(before: i64, after: i64, length: i64, span: Option<[f64; 2]>) -> i64 {
    match span {
        None => before - (length - (after - before)).max(0) / 2,
        Some([first, last]) => {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let unseen = ((first + last) * length as f64).round() as i64;
            (before + after - unseen).div_euclid(2)
        }
    }
}

/// `ms` in half ticks.
fn half_ticks(frames: &Frames, ms: u32) -> i64 {
    i64::from(ms) * 2 * i64::try_from(frames.ticks_per_second).unwrap_or(i64::MAX) / 1000
}

/// Half way between the frame `f` and the one before it, in half ticks: when what `f` is the first
/// to show began.
fn half_before(frames: &Frames, f: usize) -> i64 {
    match f.checked_sub(1) {
        Some(before) => frames.pts[before] + frames.pts[f],
        None => 3 * frames.pts[f] - frames.pts.get(1).copied().unwrap_or(frames.pts[f]),
    }
}

/// When each slide of `plan` that states its steps' starts comes in, in half ticks: at the first of
/// the frames before its first still state (of `runs`) that show it.
fn slide_starts(
    frames: &Frames,
    plan: &[PlannedSlide],
    runs: &[(usize, usize)],
) -> BTreeMap<usize, i64> {
    let shown = |f: usize| slide_of(plan, frames.corner[f]);
    let mut starts = BTreeMap::new();
    for &(a, b) in runs {
        let Some(slide) = shown(a.midpoint(b)) else {
            continue;
        };
        if plan[slide - 1].starts.is_some() {
            starts.entry(slide).or_insert_with(|| {
                let first = (0..a).rev().take_while(|&f| shown(f) == Some(slide)).last();
                half_before(frames, first.unwrap_or(a))
            });
        }
    }
    starts
}

/// `runs` without the still states a step whose start is planned rests in on its way.
fn without_rests(
    frames: &Frames,
    plan: &[PlannedSlide],
    slides: &BTreeMap<usize, i64>,
    mut runs: Vec<(usize, usize)>,
) -> Vec<(usize, usize)> {
    runs.retain(|&(a, b)| {
        !slides.iter().any(|(&slide, &comes)| {
            let planned = &plan[slide - 1];
            let starts = planned.starts.iter().flatten();
            starts.zip(&planned.steps).any(|(&start, &length)| {
                let from = comes + half_ticks(frames, start);
                let to = from + half_ticks(frames, length);
                2 * frames.pts[a] >= from && 2 * frames.pts[b] <= to
            })
        })
    });
    runs
}

/// Starts the steps whose starts are planned there, all as much later as the movie plays them: the
/// middle one of how much later each seems to start by what it shows.
fn start_as_planned(
    frames: &Frames,
    plan: &[PlannedSlide],
    slides: &BTreeMap<usize, i64>,
    changes: &mut [Change],
) {
    let planned = |c: &Change| {
        let start = plan[c.slide - 1].starts.as_ref()?.get(c.step? - 1)?;
        Some(slides.get(&c.slide)? + half_ticks(frames, *start))
    };
    let mut later: Vec<i64> = changes
        .iter()
        .filter_map(|c| Some(c.start - planned(c)?))
        .collect();
    later.sort_unstable();
    let Some(&later) = later.get(later.len() / 2) else {
        return;
    };
    for change in changes {
        if let Some(start) = planned(change) {
            change.start = start + later;
        }
    }
}

/// [`read_timeline`] with frames within `still` of the one before taken as still and the
/// transitions placed by `spans`.
pub fn read_timeline_within(
    frames: &Frames,
    plan: &[PlannedSlide],
    still: u8,
    spans: &Spans,
) -> Result<Timeline, String> {
    let runs = plan_stills(frames, plan, still);
    let slides = slide_starts(frames, plan, &runs);
    let merged = without_rests(frames, plan, &slides, runs);
    // The plan's changes in order.
    let mut expected = Vec::new();
    for (s, slide) in plan.iter().enumerate() {
        if s > 0 || slide.transition_ms.is_some() {
            expected.push((s + 1, None, slide.transition_ms.unwrap_or(0)));
        }
        for (k, length) in slide.steps.iter().enumerate() {
            expected.push((s + 1, Some(k + 1), *length));
        }
    }
    if merged.len() != expected.len() + 1 {
        let listing: Vec<String> = merged
            .iter()
            .map(|(a, b)| {
                format!(
                    "{}-{} ms slide {:?}",
                    ms_of(frames.pts[*a], frames.ticks_per_second),
                    ms_of(frames.pts[*b], frames.ticks_per_second),
                    slide_of(plan, frames.corner[a.midpoint(*b)])
                )
            })
            .collect();
        return Err(format!(
            "the movie shows {} still states, the plan {}:\n{}",
            merged.len(),
            expected.len() + 1,
            listing.join("\n")
        ));
    }
    let mut stills = Vec::new();
    // Slide 0 is the black a movie that opens on black starts from.
    let mut slide = usize::from(!opens_on_black(plan));
    let mut step = 0;
    for (r, (a, b)) in merged.iter().enumerate() {
        if r > 0 {
            let (s, k, _) = expected[r - 1];
            slide = s;
            step = k.unwrap_or(0);
        }
        let corner = frames.corner[a.midpoint(*b)];
        let seen = slide_of(plan, corner);
        let black = slide == 0 && seen.is_none() && is_black(corner);
        if seen != Some(slide) && !black {
            return Err(format!(
                "still state {r} at {} ms shows slide {seen:?}, the plan slide {slide}",
                ms_of(frames.pts[*a], frames.ticks_per_second)
            ));
        }
        stills.push(Still {
            first: *a,
            last: *b,
            slide,
            step,
        });
    }
    let mut changes = Vec::new();
    for (r, &(slide, step, length)) in expected.iter().enumerate() {
        let before = &stills[r];
        let after = &stills[r + 1];
        let a = &frames.thumbs[before.first.midpoint(before.last)];
        let b = &frames.thumbs[after.first.midpoint(after.last)];
        let first = (before.last + 1..after.first)
            .chain(after.first..=after.first)
            .find(|&f| largest_difference(&frames.thumbs[f], a) > DETECT)
            .unwrap_or(before.last + 1);
        let short = |f: &usize| largest_difference(&frames.thumbs[*f], b) > DETECT;
        // A change that ends by a small step, as a slide under the light of a cover does, stands
        // still for its last frames: they belong to it and not to the state after it. What the
        // movie still mends once the change's length is over is its own coding.
        let ticks = i64::try_from(frames.ticks_per_second).unwrap_or(i64::MAX);
        let over = frames.pts[first] + i64::from(length) * ticks / 1000;
        let shows = |f: &usize| short(f) && (length == 0 || frames.pts[*f] <= over);
        let last = (after.first..=after.last)
            .take_while(shows)
            .last()
            .or_else(|| (first..after.first).rev().find(shows))
            .unwrap_or(first);
        // In half ticks: the midpoints between frames are whole numbers.
        let half_before = half_before(frames, first);
        let half_after = match frames.pts.get(last + 1) {
            Some(next) => frames.pts[last] + next,
            None => 2 * frames.pts[last],
        };
        let planned = half_ticks(frames, length);
        // A cut shows at once, whatever its name.
        let span = match (step, &plan[slide - 1].transition) {
            (None, Some(name)) if length > 0 => Some(spans.of(name)?),
            _ => None,
        };
        changes.push(Change {
            slide,
            step,
            length,
            first,
            last,
            start: start_of(half_before, half_after, planned, span),
        });
    }
    start_as_planned(frames, plan, &slides, &mut changes);
    Ok(Timeline { changes, stills })
}

/// The movie's length in ms: from its first frame to the end of its last, the last lasting
/// as long as the one before it.
pub fn movie_length_ms(frames: &Frames) -> u64 {
    let (Some(&first), Some(&last)) = (frames.pts.first(), frames.pts.last()) else {
        return 0;
    };
    let interval = frames
        .pts
        .len()
        .checked_sub(2)
        .map_or(0, |i| last - frames.pts[i]);
    u64::try_from(ms_of(last + interval - first, frames.ticks_per_second)).unwrap_or(0)
}

/// Whether `frames` are a movie of `plan`, checked before anything is written from them: the
/// slides its still states show by their backgrounds, in order, are the plan's slides, one to
/// the last, and its length is within [`LENGTH_SLACK_MS`] and a tenth of the plan's. A movie of
/// another case (an export that addressed another presentation of the same name) fails one or
/// the other, since every case starts from the same backgrounds but none has the same slide
/// count and length as another.
pub fn verify_movie(
    frames: &Frames,
    plan: &[PlannedSlide],
    gap_ms: u32,
    still: u8,
) -> Result<(), String> {
    let mut seen: Vec<usize> = Vec::new();
    for (r, (a, b)) in plan_stills(frames, plan, still).into_iter().enumerate() {
        let corner = frames.corner[a.midpoint(b)];
        if r == 0 && opens_on_black(plan) && is_black(corner) {
            continue;
        }
        let Some(slide) = slide_of(plan, corner) else {
            return Err(format!(
                "the movie is not of this plan: the still state at {} ms shows no planned background",
                ms_of(frames.pts[a], frames.ticks_per_second)
            ));
        };
        if seen.last() != Some(&slide) {
            seen.push(slide);
        }
    }
    let planned: Vec<usize> = (1..=plan.len()).collect();
    if seen != planned {
        return Err(format!(
            "the movie is not of this plan: its still states show slides {seen:?}, the plan has {}",
            plan.len()
        ));
    }
    let length = movie_length_ms(frames);
    let expected = planned_length_ms(plan, gap_ms);
    let slack = LENGTH_SLACK_MS + expected / 10;
    if length.abs_diff(expected) > slack {
        return Err(format!(
            "the movie is not of this plan: it plays {length} ms, the plan {expected} ms (within {slack} ms)"
        ));
    }
    Ok(())
}

/// A frame kept as a reference.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub index: usize,
    pub slide: usize,
    /// The step, or `None` for a frame of the transition into the slide.
    pub step: Option<usize>,
    /// The time into the step or the transition, in ms.
    pub t: u32,
}

impl Kept {
    /// The file the frame is written to.
    pub fn file(&self) -> String {
        match self.step {
            Some(k) => format!("s{}-k{k}-t{}.png", self.slide, self.t),
            None => format!("s{}-tr-t{}.png", self.slide, self.t),
        }
    }
}

/// `pts` in whole ms, rounded.
fn ms_of(pts: i64, ticks: u64) -> i64 {
    let ticks = i64::try_from(ticks).unwrap_or(i64::MAX);
    (pts * 1000 + ticks / 2).div_euclid(ticks)
}

/// The whole ms from `from` (half ticks) to the frame time `pts`, rounded; 0 before it.
fn ms_between(from: i64, pts: i64, ticks: u64) -> u32 {
    let half = 2 * i64::try_from(ticks).unwrap_or(i64::MAX);
    let ms = ((2 * pts - from) * 1000 + half / 2).div_euclid(half);
    u32::try_from(ms.max(0)).unwrap_or(u32::MAX)
}

/// The frames kept: each still state's middle frame (but the black a movie opens on), and in
/// each change the frames nearest a quarter, a half and three quarters of its planned length.
pub fn keep(frames: &Frames, timeline: &Timeline) -> Vec<Kept> {
    let ticks = frames.ticks_per_second;
    let half_ticks = 2 * i64::try_from(ticks).unwrap_or(i64::MAX);
    let mut out = Vec::new();
    // Where each still state's step started: the change before it, or the slide's start.
    for (r, still) in timeline.stills.iter().enumerate() {
        // The black a movie opens on is no slide's drawing.
        if still.slide == 0 {
            continue;
        }
        let middle = still.first.midpoint(still.last);
        let start = match r.checked_sub(1).map(|p| &timeline.changes[p]) {
            None => 0,
            Some(c) if c.step.is_some() => c.start,
            // After a transition, step 0 starts when the transition ends.
            Some(c) => c.start + i64::from(c.length) * half_ticks / 1000,
        };
        out.push(Kept {
            index: middle,
            slide: still.slide,
            step: Some(still.step),
            t: ms_between(start, frames.pts[middle], ticks),
        });
    }
    for change in &timeline.changes {
        if change.length == 0 || change.last <= change.first {
            continue;
        }
        let length = i64::from(change.length) * half_ticks / 1000;
        let mut picked = Vec::new();
        for quarter in 1..=3 {
            let at = change.start + length * quarter / 4;
            let index = (change.first..=change.last)
                .min_by_key(|&f| (2 * frames.pts[f] - at).abs())
                .unwrap_or(change.first);
            if !picked.contains(&index) {
                picked.push(index);
            }
        }
        for index in picked {
            out.push(Kept {
                index,
                slide: change.slide,
                step: change.step,
                t: ms_between(change.start, frames.pts[index], ticks),
            });
        }
    }
    out.sort_by_key(|k| k.index);
    out
}

fn run_tool(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// ffmpeg's version line.
pub fn ffmpeg_version() -> Result<String, String> {
    let text = run_tool("ffmpeg", &["-version"])?;
    Ok(text.lines().next().unwrap_or_default().to_owned())
}

/// The movie's size, time base and frame presentation times.
fn probe(movie: &Path) -> Result<(usize, usize, u64, Vec<i64>), String> {
    let path = movie.to_str().ok_or("the movie's path is not text")?;
    let stream = run_tool(
        "ffprobe",
        &[
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,time_base",
            "-of",
            "csv=p=0",
            path,
        ],
    )?;
    let fields: Vec<&str> = stream.trim().split(',').collect();
    let [w, h, base] = fields.as_slice() else {
        return Err(format!("ffprobe printed {stream:?} for the stream"));
    };
    let width: usize = w.parse().map_err(|_| format!("width {w}"))?;
    let height: usize = h.parse().map_err(|_| format!("height {h}"))?;
    let ticks: u64 = base
        .strip_prefix("1/")
        .and_then(|t| t.parse().ok())
        .ok_or_else(|| format!("time base {base}"))?;
    let times = run_tool(
        "ffprobe",
        &[
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "frame=best_effort_timestamp",
            "-of",
            "csv=p=0",
            path,
        ],
    )?;
    let pts = times
        .lines()
        .map(|l| l.trim().trim_end_matches(','))
        .filter(|l| !l.is_empty())
        .map(|l| l.parse::<i64>().map_err(|_| format!("a frame time {l}")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((width, height, ticks, pts))
}

/// Every frame of `movie`, decoded as BT.709, handed to `each` with its index.
fn decode(
    movie: &Path,
    width: usize,
    height: usize,
    mut each: impl FnMut(usize, &[u8]) -> Result<(), String>,
) -> Result<usize, String> {
    let mut child = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(movie)
        .args(["-vf", DECODE, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    let stdout = child.stdout.take().ok_or("ffmpeg gave no output")?;
    let mut reader = BufReader::with_capacity(width * height * 3, stdout);
    let mut frame = vec![0u8; width * height * 3];
    let mut index = 0;
    let result = loop {
        match reader.read_exact(&mut frame) {
            Ok(()) => {
                if let Err(e) = each(index, &frame) {
                    break Err(e);
                }
                index += 1;
            }
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => break Ok(index),
            Err(e) => break Err(format!("ffmpeg output: {e}")),
        }
    };
    let _ = child.kill();
    let status = child.wait().map_err(|e| format!("ffmpeg: {e}"))?;
    if result.is_ok() && !status.success() {
        return Err(format!("ffmpeg exited with {status}"));
    }
    result
}

/// The thumbnail of a frame: each cell's mean, rounded.
fn thumbnail(frame: &[u8], width: usize, height: usize) -> Vec<u8> {
    let (cw, ch) = (width / CELL, height / CELL);
    let mut out = Vec::with_capacity(cw * ch * 3);
    for cy in 0..ch {
        for cx in 0..cw {
            let mut sum = [0u32; 3];
            for y in cy * CELL..(cy + 1) * CELL {
                let row = &frame[(y * width + cx * CELL) * 3..(y * width + (cx + 1) * CELL) * 3];
                for px in row.as_chunks::<3>().0 {
                    for (total, channel) in sum.iter_mut().zip(px) {
                        *total += u32::from(*channel);
                    }
                }
            }
            let n = u32::try_from(CELL * CELL).unwrap_or(u32::MAX);
            for s in sum {
                out.push(u8::try_from((s + n / 2) / n).unwrap_or(u8::MAX));
            }
        }
    }
    out
}

/// Reads `movie` into its reduced frames.
pub fn read_frames(movie: &Path) -> Result<Frames, String> {
    let (width, height, ticks, pts) = probe(movie)?;
    let mut corner = Vec::new();
    let mut thumbs = Vec::new();
    decode(movie, width, height, |_, frame| {
        let at = (8 * width + 8) * 3;
        corner.push([frame[at], frame[at + 1], frame[at + 2]]);
        thumbs.push(thumbnail(frame, width, height));
        Ok(())
    })?;
    if thumbs.len() != pts.len() {
        return Err(format!(
            "{} frames decoded, {} times read",
            thumbs.len(),
            pts.len()
        ));
    }
    Ok(Frames {
        width,
        height,
        ticks_per_second: ticks,
        pts,
        corner,
        thumbs,
    })
}

fn sha256(path: &Path) -> Result<String, String> {
    sha256_file(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_png(path: &Path, rgb: &[u8], width: usize, height: usize) -> Result<(), String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(
            &mut out,
            u32::try_from(width).map_err(|e| e.to_string())?,
            u32::try_from(height).map_err(|e| e.to_string())?,
        );
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(rgb).map_err(|e| e.to_string())?;
    }
    fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

/// A movie the probe's export made in its job folder in `PowerPoint`'s container.
struct Exported {
    job: PathBuf,
    copy: PathBuf,
    movie: PathBuf,
}

impl Exported {
    /// Removes the job folder; the export has closed its deck.
    fn remove(&self) -> Result<(), String> {
        for file in [&self.movie, &self.copy] {
            if file.exists() {
                fs::remove_file(file).map_err(|e| format!("{}: {e}", file.display()))?;
            }
        }
        fs::remove_dir(&self.job).map_err(|e| format!("{}: {e}", self.job.display()))
    }
}

/// Saves `deck` as a movie through the probe's export, under the lock, into a job folder in
/// `PowerPoint`'s container. The copy is named after the case and this process
/// ([`job_deck_name`]): the export addresses the presentation by that name, so a deck of another
/// case or run still open in `PowerPoint` is never taken for it.
fn export(deck: &Path) -> Result<Exported, String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let pid = std::process::id();
    let job = PathBuf::from(home)
        .join(CONTAINER_FOLDER)
        .join(format!("playback-{pid}"));
    fs::create_dir_all(&job).map_err(|e| format!("{}: {e}", job.display()))?;
    let copy = job.join(job_deck_name(deck, pid));
    fs::copy(deck, &copy).map_err(|e| format!("{}: {e}", deck.display()))?;
    let made = job.join("movie.mp4");
    let output = Command::new(EXPORT)
        .arg(&copy)
        .arg(&made)
        .output()
        .map_err(|e| format!("{EXPORT}: {e}"))?;
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.status.success() || !said.contains("EXPORTED") {
        // The folder stays: PowerPoint may still hold the deck.
        return Err(format!(
            "the movie export failed ({}): {}",
            output.status,
            said.trim()
        ));
    }
    if said.contains("LEFT OPEN") || said.contains("ON SCREEN") {
        return Err(format!(
            "the export left PowerPoint with a window: {}",
            said.trim()
        ));
    }
    Ok(Exported {
        job,
        copy,
        movie: made,
    })
}

/// `deck`'s movie (exported, or `movie` when given) read and checked against `planned` where it
/// is, and only then copied to `out` as `movie.mp4`, so a movie of another case never replaces
/// this case's references.
fn movie_of(
    deck: &Path,
    movie: Option<&Path>,
    planned: &[PlannedSlide],
    gap_ms: u32,
    still: u8,
    out: &Path,
) -> Result<(Frames, Timeline), String> {
    let exported = match movie {
        Some(_) => None,
        None => Some(export(deck)?),
    };
    let source = match (&exported, movie) {
        (Some(e), _) => e.movie.clone(),
        (None, Some(given)) => given.to_path_buf(),
        (None, None) => return Err("no movie".into()),
    };
    let read = read_frames(&source).and_then(|frames| {
        verify_movie(&frames, planned, gap_ms, still)?;
        let timeline = read_timeline_within(&frames, planned, still, &Spans::measured()?)?;
        Ok((frames, timeline))
    });
    let read = match read {
        Ok(read) => read,
        Err(e) => {
            if let Some(exported) = &exported {
                exported.remove()?;
            }
            return Err(e);
        }
    };
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let movie_path = out.join("movie.mp4");
    match &exported {
        Some(exported) => {
            move_file(&exported.movie, &movie_path)
                .map_err(|e| format!("{}: {e}", movie_path.display()))?;
            exported.remove()?;
        }
        None => {
            fs::copy(&source, &movie_path).map_err(|e| format!("{}: {e}", source.display()))?;
        }
    }
    Ok(read)
}

/// The playback mode: `deck` (with its plan) saved as a movie, or `movie` when given, read
/// into its steps and transitions; the kept frames, `movie.json` and the movie written to
/// `out`. Returns how many frames were kept.
pub fn run(
    deck: &Path,
    plan: &Path,
    out: &Path,
    movie: Option<&Path>,
    repo_root: &Path,
) -> Result<usize, String> {
    let plan_text = fs::read_to_string(plan).map_err(|e| format!("{}: {e}", plan.display()))?;
    let planned = read_plan(&plan_text)?;
    let gap_ms = read_gap_ms(&plan_text)?;
    let still = plan_still(&plan_text)?;
    let (frames, timeline) = movie_of(deck, movie, &planned, gap_ms, still, out)?;
    let movie_path = out.join("movie.mp4");
    let kept = keep(&frames, &timeline);
    for entry in fs::read_dir(out).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == "png") {
            fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    let mut next = kept.iter().peekable();
    decode(&movie_path, frames.width, frames.height, |index, frame| {
        while let Some(k) = next.peek() {
            if k.index != index {
                break;
            }
            write_png(&out.join(k.file()), frame, frames.width, frames.height)?;
            next.next();
        }
        Ok(())
    })?;
    let ticks = frames.ticks_per_second;
    let entries: Vec<Value> = kept
        .iter()
        .map(|k| {
            json!({
                "file": k.file(),
                "pts": frames.pts[k.index],
                "slide": k.slide,
                "step": k.step,
                "transition": k.step.is_none(),
                "t": k.t,
                "moving": timeline.changes.iter().any(|c| c.slide == k.slide && c.step == k.step && (c.first..=c.last).contains(&k.index)),
            })
        })
        .collect();
    let changes: Vec<Value> = timeline
        .changes
        .iter()
        .map(|c| {
            json!({
                "slide": c.slide,
                "step": c.step,
                "length_ms": c.length,
                "first_pts": frames.pts[c.first],
                "last_pts": frames.pts[c.last],
                "start_half_pts": c.start,
            })
        })
        .collect();
    let mut header = report::header()?;
    header.insert(
        "export".into(),
        json!("save as movie (testing/powerpoint-probes/playback/run.sh)"),
    );
    header.insert("ffmpeg".into(), json!(ffmpeg_version()?));
    header.insert("decode".into(), json!(DECODE));
    header.insert(
        "deck".into(),
        json!({"path": report::shown_path(deck, Some(repo_root)), "sha256": sha256(deck)?}),
    );
    header.insert(
        "movie".into(),
        json!({"sha256": sha256(&movie_path)?, "width": frames.width, "height": frames.height, "ticks_per_second": ticks, "frames": frames.pts.len()}),
    );
    header.insert(
        "reading".into(),
        json!({"cell": CELL, "still": still, "min_run": MIN_RUN, "blip": BLIP, "blip_frames": BLIP_FRAMES, "detect": DETECT, "background": BACKGROUND}),
    );
    header.insert("changes".into(), Value::Array(changes));
    header.insert("frames".into(), Value::Array(entries));
    let text = serde_json::to_string_pretty(&Value::Object(header)).map_err(|e| e.to_string())?;
    fs::write(out.join("movie.json"), text + "\n").map_err(|e| e.to_string())?;
    Ok(kept.len())
}
