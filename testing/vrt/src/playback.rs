//! `--against playback`: each frame `testing/reference playback` kept of PowerPoint's movie of a
//! `playback` case, beside `typeslides-playback`'s drawing of the same position through
//! `typecore-raster` at the movie's size (`docs/design/playback.md`, 「비교와 허용 오차」).
//!
//! A frame of a click step is the slide's state at that step and time; a frame of a transition
//! is the outgoing slide's last step at its end and the incoming slide's start composed at that
//! time. A frame taken while something moves is compared with the drawings half a frame before
//! and after its time as well, and the closest counts: the time of a change is read from the
//! movie to a frame. A pixel differs when a channel differs by more than [`NOISE`], the movie's
//! compression error on still frames. A transition frame of a `p:random` slide is compared with
//! the slide drawn through every transition PowerPoint may pick for it, and the closest counts:
//! PowerPoint picks anew on every run, so the frame shows one of those picks.
//!
//! A case whose references hold `show.json` instead was played as a slide show
//! (`testing/reference slideshow`): each picture is what the slide shows after the inputs the
//! record names, replayed through the show's plan, and is stale when its deck or the PowerPoint
//! build differs. The boxes a picture names as `chrome` (the show's control bar) are left out of
//! its comparison.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;
use sha2::{Digest, Sha256};
use typecore_font::FontFace;
use typeslides_model::deck::Deck;
use typeslides_playback::transition::{Transition, stated};
use typeslides_playback::{
    At, Fired, Frame, Heard, Input, Position, Route, ShowPlan, SlidePicture, SlideRedraw,
    SlideTimeline, play_redrawn, transition_into, transition_into_as,
};
use typeslides_render::{RenderOptions, render_slide};

use crate::cases::Case;
use crate::diff::{Difference, Rgba, STRONG, read_png};
use crate::powerpoint::{Tolerance, installed_build};
use crate::powerpoint_fonts::FontIndex;
use crate::raster;

/// The movie's compression error: a still frame decoded as BT.709 is within 5 levels of
/// PowerPoint's own PDF of the slide in every channel (`testing/powerpoint-probes/playback`).
pub const NOISE: u8 = 5;
/// Half a frame of a 30 fps movie, in ms.
const HALF_FRAME: u32 = 16;
/// The step a slide-show picture's window is searched in, in ms: two frames of a 60 Hz display.
const WINDOW_STEP: u32 = 33;

/// One frame compared.
pub struct Row {
    pub case: String,
    pub file: String,
    pub diff: Difference,
    /// The time drawn, which may be half a frame from the frame's.
    pub drawn_t: u32,
    pub stale: bool,
}

/// The tolerances of `playback.tsv`, by case and frame file.
pub type Tolerances = BTreeMap<(String, String), Tolerance>;

/// `playback.tsv`'s lines: the case, the frame file, the most differing and strong pixels and
/// the reason.
pub fn parse_tolerances(text: &str, record: bool) -> Result<Tolerances, String> {
    let mut out = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [case, file, differing, strong, reason] = cols[..] else {
            return Err(format!(
                "playback.tsv line {}: five tab-separated columns expected, {} found",
                number + 1,
                cols.len()
            ));
        };
        let count = |what: &str, value: &str| {
            value
                .parse::<u64>()
                .map_err(|e| format!("playback.tsv line {}: {what}: {e}", number + 1))
        };
        if !record && reason.trim().is_empty() {
            return Err(format!(
                "playback.tsv line {}: {case} {file} has no reason",
                number + 1
            ));
        }
        out.insert(
            (case.to_owned(), file.to_owned()),
            Tolerance {
                differing: count("differing", differing)?,
                strong: count("strong", strong)?,
                reason: reason.to_owned(),
            },
        );
    }
    Ok(out)
}

/// `tolerances` written as `playback.tsv`.
pub fn write_tolerances(tolerances: &Tolerances) -> String {
    let mut out = format!(
        "# differing: a channel past {NOISE} levels (the movie's compression error); strong: past {STRONG}\n# case\tframe\tdiffering\tstrong\treason\n"
    );
    for ((case, file), t) in tolerances {
        out.push_str(&format!(
            "{case}\t{file}\t{}\t{}\t{}\n",
            t.differing, t.strong, t.reason
        ));
    }
    out
}

/// How two images differ, a pixel counting when a channel differs by more than `floor`.
pub fn difference_above(a: &Rgba, b: &Rgba, floor: u8) -> Difference {
    if (a.width, a.height) != (b.width, b.height) {
        let larger = u64::from(a.width.max(b.width)) * u64::from(a.height.max(b.height));
        return Difference {
            pixels: larger,
            strong: larger,
            max_delta: u8::MAX,
            total: larger,
        };
    }
    let mut out = Difference {
        pixels: 0,
        strong: 0,
        max_delta: 0,
        total: u64::from(a.width) * u64::from(a.height),
    };
    for (pa, pb) in a
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.pixels.as_chunks::<4>().0)
    {
        let delta = pa
            .iter()
            .zip(pb)
            .map(|(x, y)| x.abs_diff(*y))
            .max()
            .unwrap_or(0);
        out.max_delta = out.max_delta.max(delta);
        if delta > floor {
            out.pixels += 1;
        }
        if delta > STRONG {
            out.strong += 1;
        }
    }
    out
}

/// `reference` with every pixel `ours` differs from by more than [`NOISE`] marked: the others
/// faded towards white, a difference up to [`STRONG`] orange, a larger one red.
fn difference_image(reference: &Rgba, ours: &Rgba) -> Rgba {
    let pixels = reference
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(ours.pixels.as_chunks::<4>().0)
        .flat_map(|(a, b)| {
            let delta = a
                .iter()
                .zip(b)
                .map(|(x, y)| x.abs_diff(*y))
                .max()
                .unwrap_or(0);
            if delta > STRONG {
                [220, 0, 0, 255]
            } else if delta > NOISE {
                [255, 150, 0, 255]
            } else {
                let fade = |c: u8| u8::try_from((u16::from(c) + 3 * 255) / 4).unwrap_or(u8::MAX);
                [fade(a[0]), fade(a[1]), fade(a[2]), 255]
            }
        })
        .collect();
    Rgba {
        width: reference.width,
        height: reference.height,
        pixels,
    }
}

/// A frame the reference names.
struct Wanted {
    file: String,
    slide: usize,
    step: Option<usize>,
    t: u32,
    moving: bool,
    /// How much later than its times a slide-show picture's moment can be, in ms (the time
    /// between asking for the capture and getting it back); 0 for a movie frame.
    window: u32,
    /// A slide-show picture's show: the inputs it played, each at its ms from the show's start,
    /// which the show plan replays to the picture's time (`t`, from the same start).
    inputs: Option<Played>,
    /// Boxes of the picture PowerPoint's own chrome covers (a slide show's control bar), as
    /// `[x0, y0, x1, y1]` in the picture's pixels, ends exclusive: not compared.
    chrome: Vec<[u32; 4]>,
}

/// An input a slide show played.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ShowInput {
    /// The right arrow: the show's next step.
    Right,
    /// The left arrow: a step back.
    Left,
    /// A press on the shape of `p:cNvPr@id` `spid`.
    Click(String),
}

/// A show's inputs, each at its ms from the show's start, in order.
type Played = Vec<(u32, ShowInput)>;

/// Each show's inputs, by its slide (from 1), from `show.json`'s `shows`.
fn shows(record: &Value) -> Result<BTreeMap<usize, Played>, Box<dyn Error>> {
    let mut out = BTreeMap::new();
    let Some(list) = record["shows"].as_array() else {
        return Ok(out);
    };
    for show in list {
        let slide = usize::try_from(show["slide"].as_u64().ok_or("a show with no slide")?)?;
        let mut inputs = Vec::new();
        for input in show["inputs"].as_array().ok_or("a show with no inputs")? {
            let at = input["at"].as_f64().ok_or("an input with no time")?;
            let ms = (at * 1000.0).round();
            if !(0.0..=f64::from(u32::MAX)).contains(&ms) {
                return Err("an input time out of range".into());
            }
            let ms = ms as u32;
            match input["do"].as_str().ok_or("an input with no kind")? {
                "start" => {}
                "right" => inputs.push((ms, ShowInput::Right)),
                "left" => inputs.push((ms, ShowInput::Left)),
                "click" => {
                    let spid = input["spid"].as_str().ok_or("a click with no spid")?;
                    inputs.push((ms, ShowInput::Click(spid.to_owned())));
                }
                other => return Err(format!("an input `{other}`").into()),
            }
        }
        inputs.sort_by_key(|(at, _)| *at);
        out.insert(slide, inputs);
    }
    Ok(out)
}

/// Where the show of slide `slide` (from 1) stands `at` ms after it started, having played
/// `inputs`, as the show plan moves.
fn replayed(
    plan: &ShowPlan,
    slide: usize,
    inputs: &[(u32, ShowInput)],
    at: u32,
) -> Result<At, Box<dyn Error>> {
    let index = slide.checked_sub(1).ok_or("slide 0")?;
    let mut route = Route::new();
    let mut position = Position::Step {
        slide: index,
        step: 0,
        t: 0,
        shown: 0,
    };
    let mut now = 0;
    for (when, input) in inputs.iter().filter(|(when, _)| *when <= at) {
        position = plan.next_routed(&position, &mut route, Input::Elapsed(when - now));
        now = *when;
        let moves = match input {
            ShowInput::Right => Some(Input::Click),
            ShowInput::Left => Some(Input::Back),
            ShowInput::Click(spid) => {
                let heard = plan.fire(&position, &mut route, &Fired::click(spid));
                (heard != Heard::Taken).then_some(Input::Click)
            }
        };
        if let Some(input) = moves {
            position = plan.next_routed(&position, &mut route, input);
        }
    }
    position = plan.next_routed(&position, &mut route, Input::Elapsed(at - now));
    match (&position, route.at(&position)) {
        (Position::Step { slide: s, .. }, Some(at)) if *s == index => Ok(at),
        _ => Err(format!("the show of slide {slide} left it: {position:?}").into()),
    }
}

fn wanted(movie: &Value) -> Result<Vec<Wanted>, Box<dyn Error>> {
    let frames = movie["frames"]
        .as_array()
        .ok_or("movie.json has no frames")?;
    let played = shows(movie)?;
    frames
        .iter()
        .map(|f| {
            let slide = usize::try_from(f["slide"].as_u64().ok_or("a frame with no slide")?)?;
            // A slide-show picture names the time it was captured at; its position is the show
            // plan's answer to the inputs played before it.
            let captured = f["captured_at"].as_f64();
            let t = match captured {
                Some(at) => (at * 1000.0).round().clamp(0.0, f64::from(u32::MAX)) as u32,
                None => u32::try_from(f["t"].as_u64().ok_or("a frame with no time")?)?,
            };
            let inputs = match captured {
                Some(_) => Some(
                    played
                        .get(&slide)
                        .cloned()
                        .ok_or("a picture of a slide no show played")?,
                ),
                None => None,
            };
            Ok(Wanted {
                file: f["file"].as_str().ok_or("a frame with no file")?.to_owned(),
                slide,
                step: f["step"].as_u64().map(usize::try_from).transpose()?,
                t,
                inputs,
                moving: f["moving"].as_bool().unwrap_or(false),
                chrome: chrome(&f["chrome"])?,
                window: f["window_ms"]
                    .as_u64()
                    .map(u32::try_from)
                    .transpose()?
                    .unwrap_or(0),
            })
        })
        .collect()
}

/// A frame's chrome boxes: `[[x0, y0, x1, y1]...]`, none when absent.
fn chrome(value: &Value) -> Result<Vec<[u32; 4]>, Box<dyn Error>> {
    let Some(list) = value.as_array() else {
        return Ok(Vec::new());
    };
    list.iter()
        .map(|b| {
            let ends: Vec<u32> = b
                .as_array()
                .ok_or("a chrome box that is not a list")?
                .iter()
                .map(|v| {
                    v.as_u64()
                        .and_then(|v| u32::try_from(v).ok())
                        .ok_or("a chrome box end that is not a whole number")
                })
                .collect::<Result<_, _>>()?;
            let [x0, y0, x1, y1] = ends[..] else {
                return Err("a chrome box of other than four ends".into());
            };
            if x1 <= x0 || y1 <= y0 {
                return Err("an empty chrome box".into());
            }
            Ok([x0, y0, x1, y1])
        })
        .collect()
}

/// `ours` with the pixels of `reference` copied into each of `boxes`, so the comparison leaves them
/// out.
fn masked(mut ours: Rgba, reference: &Rgba, boxes: &[[u32; 4]]) -> Rgba {
    if (ours.width, ours.height) != (reference.width, reference.height) {
        return ours;
    }
    let width = ours.width as usize;
    for &[x0, y0, x1, y1] in boxes {
        for y in y0.min(ours.height)..y1.min(ours.height) {
            let row = y as usize * width * 4;
            let (a, b) = (
                row + x0.min(ours.width) as usize * 4,
                row + x1.min(ours.width) as usize * 4,
            );
            ours.pixels[a..b].copy_from_slice(&reference.pixels[a..b]);
        }
    }
    ours
}

/// The slide at rest of each slide of `deck`, and its timeline.
struct Slides {
    rest: Vec<Frame>,
    timelines: Vec<SlideTimeline>,
}

fn slides(deck: &Deck, options: &RenderOptions<'_>) -> Result<Slides, Box<dyn Error>> {
    let timelines = (0..deck.slides.len())
        .map(|index| SlideTimeline::read(deck, index))
        .collect::<Result<Vec<_>, _>>()?;
    // Each slide is drawn as the outgoing side of the change into the next, which a morph by
    // word or letter needs its words drawn apart for; grouping draws the same pixels.
    let mut rest = Vec::new();
    for (index, timeline) in timelines.iter().enumerate() {
        let drawing = match timelines.get(index + 1) {
            Some(next) => timeline.drawing_into(options, next),
            None => timeline.drawing(options),
        };
        rest.push(Frame::at_rest(render_slide(deck, index, &drawing)?));
    }
    Ok(Slides { rest, timelines })
}

/// What a frame shows of a slide.
enum Moment {
    /// The slide at a position of its timeline.
    Step(At),
    /// The transition into it, this many ms in.
    Change(u32),
}

/// The drawings of slide `slide` (1-based) at `moment`: one, or for the transition of a
/// `p:random` slide one per transition PowerPoint may pick.
fn draw(
    deck: &Deck,
    options: &RenderOptions<'_>,
    s: &Slides,
    slide: usize,
    moment: &Moment,
) -> Result<Vec<Frame>, Box<dyn Error>> {
    let index = slide.checked_sub(1).ok_or("slide 0")?;
    let rest = s.rest.get(index).ok_or("no such slide")?;
    let timeline = &s.timelines[index];
    let redraw = |i: usize| SlideRedraw {
        deck,
        index: i,
        options: s.timelines[i].drawing(options),
    };
    match *moment {
        Moment::Step(ref at) => Ok(vec![
            play_redrawn(rest, timeline, at, &redraw(index))?.frame,
        ]),
        Moment::Change(t) => {
            let picture = |i: usize| SlidePicture {
                rest: &s.rest[i],
                timeline: &s.timelines[i],
            };
            // The movie plays the first slide's transition from black; black has no effects,
            // so the slide's own timeline stands in for the outgoing one.
            let Some(previous) = index.checked_sub(1) else {
                let black = Frame::black(rest)?;
                let from = SlidePicture {
                    rest: &black,
                    timeline,
                };
                return Ok(vec![
                    transition_into(deck, index, from, picture(index), t)?.frame,
                ]);
            };
            let into = &deck.slides[index];
            let choices = Transition::choices(stated(deck, into).map(|(t, _)| t), &into.key);
            if choices.is_empty() {
                return Err(format!("slide {slide} states no transition").into());
            }
            let (from, to) = (redraw(previous), redraw(index));
            let mut frames = Vec::with_capacity(choices.len());
            for kind in &choices {
                frames.push(
                    transition_into_as(
                        picture(previous),
                        picture(index),
                        kind,
                        t,
                        Some((&from, &to)),
                    )?
                    .frame,
                );
            }
            Ok(frames)
        }
    }
}

/// The installed ffmpeg's version line, as `testing/reference playback` records it.
fn installed_ffmpeg() -> Result<String, Box<dyn Error>> {
    let output = std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned())
}

fn on_white_at(frame: &Frame, width: u32) -> Result<Rgba, Box<dyn Error>> {
    let scale = f64::from(width) / frame.list.bounds().width;
    let faces: &[Arc<FontFace>] = &frame.faces;
    Ok(raster::over_white(&typecore_raster::render(
        &frame.list,
        faces,
        scale,
    )?))
}

/// Every frame the reference of `case` holds, drawn and compared; each drawing written into
/// `out/<case>/` as `<frame>.raster.png`, with a `<frame>.diff.png` where it differs.
pub fn run_case(
    case: &Case,
    root: &Path,
    fonts: &FontIndex,
    out: &Path,
) -> Result<Vec<Row>, Box<dyn Error>> {
    let deck_path = root.join(&case.deck);
    let references = root
        .join("testing/vrt/cases")
        .join(&case.name)
        .join("playback");
    // A slide show's pictures (`testing/reference slideshow`) are lossless screen captures: no
    // movie, no ffmpeg.
    let show = references.join("show.json").exists();
    let record = references.join(if show { "show.json" } else { "movie.json" });
    let movie: Value = serde_json::from_str(&fs::read_to_string(record)?)?;
    let bytes = fs::read(&deck_path)?;
    let sha = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    // A reference is stale when its deck, the PowerPoint build that made the movie or the
    // ffmpeg that decoded it differ from the deck and the tools here.
    let stale = movie["deck"]["sha256"].as_str() != Some(sha.as_str())
        || movie["powerpoint"]["build"].as_str() != Some(installed_build(root)?.as_str())
        || (!show && movie["ffmpeg"].as_str() != Some(installed_ffmpeg()?.as_str()));
    let deck = typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes)?)?.deck;
    let faces = fonts.app_faces()?;
    let options = RenderOptions {
        text: Some(fonts.text_fonts(&faces)),
        text_ranges: true,
        graphic_parts: true,
        ..RenderOptions::default()
    };
    let s = slides(&deck, &options)?;
    let plan = ShowPlan::new(&deck);
    let case_out = out.join(&case.name);
    fs::create_dir_all(&case_out)?;
    let mut rows = Vec::new();
    for w in wanted(&movie)? {
        let reference = read_png(&references.join(&w.file))?;
        // A slide-show picture shows some moment of its window.
        let times: Vec<u32> = if w.window > 0 {
            (0..=w.window / WINDOW_STEP)
                .map(|k| w.t + k * WINDOW_STEP)
                .chain([w.t + w.window])
                .collect()
        } else if w.moving {
            vec![w.t, w.t.saturating_sub(HALF_FRAME), w.t + HALF_FRAME]
        } else {
            vec![w.t]
        };
        let mut best: Option<(Difference, u32, Rgba)> = None;
        for t in times {
            let moment = match (&w.inputs, w.step) {
                (Some(inputs), _) => Moment::Step(replayed(&plan, w.slide, inputs, t)?),
                (None, Some(step)) => Moment::Step(At::step(step, t)),
                (None, None) => Moment::Change(t),
            };
            let t = match &moment {
                Moment::Step(at) => at.t,
                Moment::Change(t) => *t,
            };
            for frame in draw(&deck, &options, &s, w.slide, &moment)? {
                let ours = masked(on_white_at(&frame, reference.width)?, &reference, &w.chrome);
                let diff = difference_above(&reference, &ours, NOISE);
                if best
                    .as_ref()
                    .is_none_or(|(b, _, _)| (diff.pixels, diff.strong) < (b.pixels, b.strong))
                {
                    best = Some((diff, t, ours));
                }
            }
        }
        let Some((diff, drawn_t, ours)) = best else {
            continue;
        };
        let stem = w.file.trim_end_matches(".png");
        raster::write_png(&ours, &case_out.join(format!("{stem}.raster.png")))?;
        if diff.pixels > 0 && (ours.width, ours.height) == (reference.width, reference.height) {
            raster::write_png(
                &difference_image(&reference, &ours),
                &case_out.join(format!("{stem}.diff.png")),
            )?;
        }
        rows.push(Row {
            case: case.name.clone(),
            file: w.file,
            diff,
            drawn_t,
            stale,
        });
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use typeslides_model::deck::Deck;
    use typeslides_playback::{ShowPlan, SlideTimeline, TriggerAt};

    use super::{NOISE, Rgba, ShowInput, difference_above, masked, replayed, wanted};

    #[test]
    fn a_chrome_box_is_left_out_and_the_rest_of_the_picture_compared() {
        let flat = |c: u8| Rgba {
            width: 4,
            height: 3,
            pixels: vec![c; 4 * 3 * 4],
        };
        let reference = flat(10);
        let mut ours = flat(200);
        // Ours differs everywhere; the box covers the lower left 2 x 1 pixels.
        ours = masked(ours, &reference, &[[0, 2, 2, 3]]);
        let diff = difference_above(&reference, &ours, NOISE);
        assert_eq!(diff.pixels, 10, "only the 10 pixels outside the box differ");
        let box_json = json!({"frames": [{"file": "a.png", "slide": 1, "step": 0, "t": 0,
            "chrome": [[0, 2, 2, 3]]}]});
        assert_eq!(
            wanted(&box_json).expect("reads")[0].chrome,
            vec![[0, 2, 2, 3]]
        );
        let empty = json!({"frames": [{"file": "a.png", "slide": 1, "step": 0, "t": 0,
            "chrome": [[2, 2, 2, 3]]}]});
        assert!(wanted(&empty).is_err(), "an empty box");
    }

    /// The playback-show deck: one click step, and a trigger sequence of one click on shape 3
    /// turning box 4 over 1000 ms.
    fn show_deck() -> Deck {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/cases/playback-show/deck.pptx");
        let bytes = std::fs::read(path).expect("the deck reads");
        typeslides_pptx::disassemble(&typeslides_pptx::read(&bytes).expect("a package"))
            .expect("a deck")
            .deck
    }

    #[test]
    fn a_show_is_replayed_through_the_show_plan() {
        let deck = show_deck();
        let plan = ShowPlan::new(&deck);
        let inputs = vec![
            (1000, ShowInput::Right),
            (3000, ShowInput::Click("3".into())),
            (3400, ShowInput::Click("3".into())),
        ];
        let stands = |inputs: &[(u32, ShowInput)], at: u32| {
            let at = replayed(&plan, 1, inputs, at).expect("replays");
            (at.step, at.t, at.triggers)
        };
        let turned = |t: u32| {
            vec![TriggerAt {
                sequence: 0,
                click: 0,
                t,
            }]
        };
        // Before any input: step 0.
        assert_eq!(stands(&inputs, 500), (0, 500, Vec::new()));
        // The trigger plays 300 ms in; the main step keeps its time.
        assert_eq!(stands(&inputs, 3300), (1, 2300, turned(300)));
        // Clicked again 400 ms in, the turn ends at once and stays so.
        let timeline = SlideTimeline::read(&deck, 0).expect("reads");
        let at = replayed(&plan, 1, &inputs, 3500).expect("replays");
        assert!((timeline.state(&at).shapes["4"].rot - 90.0).abs() < 1e-9);
        // A press elsewhere than a trigger is the show's own click, and the left arrow undoes it.
        let away = [(1000, ShowInput::Click("2".into())), (1500, ShowInput::Left)];
        assert_eq!(stands(&away, 1200).0, 1);
        assert_eq!(stands(&away, 1700).0, 0);
    }

    #[test]
    fn a_shows_inputs_are_read_in_order_and_an_unknown_one_is_refused() {
        let show = json!({"shows": [{"slide": 1, "inputs": [{"do": "start", "at": 0.0},
            {"do": "right", "at": 1.5}, {"do": "click", "at": 1.0, "spid": "3"},
            {"do": "left", "at": 2.0}]}], "frames": [{"file": "a.png", "slide": 1,
            "captured_at": 2.5}]});
        let frame = &wanted(&show).expect("reads")[0];
        assert_eq!(frame.t, 2500);
        assert_eq!(
            frame.inputs,
            Some(vec![
                (1000, ShowInput::Click("3".into())),
                (1500, ShowInput::Right),
                (2000, ShowInput::Left),
            ])
        );
        let unknown = json!({"shows": [{"slide": 1, "inputs": [{"do": "wave", "at": 0.5}]}],
            "frames": []});
        assert!(wanted(&unknown).is_err());
    }
}
