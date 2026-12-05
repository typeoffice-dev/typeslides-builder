//! The slide show's pictures at fixed positions, hashed: `playback-display-list` is the display
//! lists (their `Debug` form), `playback-raster` the raster backend's premultiplied RGBA at
//! scale 1 and `playback-next-change` what the playback answers a viewer asks next, each stage
//! one hash over the positions in order, each position's label hashed before its answer. The
//! answers are functions of the deck, its fonts and the position alone (`docs/design/playback.md`,
//! 「시간은 입력이다」), so every platform gives the same hashes.
//!
//! The positions are fixed by the deck: every step of every slide at its start, its middle and
//! the time it settles at, and the change into every slide with a transition at the start, the
//! quarters and the end of the transition.

use std::fmt::{self, Write as _};

use sha2::{Digest, Sha256};
use typeslides_model::deck::Deck;
use typeslides_playback::transition::Transition;
use typeslides_playback::{
    At, Frame, PlaybackError, SlidePicture, SlideRedraw, SlideTimeline, play_redrawn,
    transition_into_redrawn,
};
use typeslides_render::{RenderOptions, Rendered, render_slide};

use crate::{HashWriter, hex};

/// How long a step that plays until something ends it is sampled over, in ms.
const OPEN_STEP: u32 = 1000;

/// A position of the show whose picture is hashed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Position {
    /// Slide `slide` (from 0) at step `step`, `t` ms into the step.
    Step { slide: usize, step: usize, t: u32 },
    /// The change into slide `slide` (from 0), `t` ms into its transition.
    Change { slide: usize, t: u32 },
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Step { slide, step, t } => write!(f, "slide {slide} step {step} t {t}"),
            Self::Change { slide, t } => write!(f, "change {slide} t {t}"),
        }
    }
}

/// Whether any slide of `deck` has timing or a transition, so a show has something to play.
pub fn has_playback(deck: &Deck) -> bool {
    deck.slides
        .iter()
        .any(|s| s.slide.timing.is_some() || s.slide.transition.is_some())
}

/// `0`, the middle and the end of a span of `end` ms, each once.
fn thirds(end: u32) -> Vec<u32> {
    let mut times = vec![0, end / 2, end];
    times.dedup();
    times
}

/// The start, the quarters and the end of a transition of `duration` ms, each once.
fn quarters(duration: u32) -> Vec<u32> {
    let mut times: Vec<u32> = (0..=4).map(|q| duration / 4 * q).collect();
    times.push(duration);
    times.dedup();
    times
}

/// The positions of `deck`, in the order they are hashed.
///
/// # Errors
///
/// The error of reading a slide's timeline.
pub fn positions(deck: &Deck) -> Result<Vec<Position>, PlaybackError> {
    let mut out = Vec::new();
    for slide in 0..deck.slides.len() {
        let timeline = SlideTimeline::read(deck, slide)?;
        for step in 0..timeline.steps() {
            let end = timeline.step_end(step).unwrap_or(OPEN_STEP);
            out.extend(
                thirds(end)
                    .into_iter()
                    .map(|t| Position::Step { slide, step, t }),
            );
        }
        if let Some(transition) = Transition::of(
            deck.slides[slide].slide.transition.as_deref(),
            &deck.slides[slide].key,
        ) && slide > 0
        {
            out.extend(
                quarters(transition.duration)
                    .into_iter()
                    .map(|t| Position::Change { slide, t }),
            );
        }
    }
    Ok(out)
}

/// `(stage, hash)` pairs of `deck`'s positions drawn from `slides`, its slides at rest drawn with
/// `options`. A slide whose effects target ranges of its shapes' paragraphs or parts of its charts
/// is drawn again with its text ranges or its chart parts apart, which its builds play on.
pub fn hashes(
    deck: &Deck,
    slides: &[Rendered],
    options: &RenderOptions<'_>,
) -> Vec<(String, String)> {
    match drawn(deck, slides, options) {
        Ok(out) => out,
        Err(e) => vec![("playback".into(), format!("error: {e}"))],
    }
}

fn drawn(
    deck: &Deck,
    slides: &[Rendered],
    options: &RenderOptions<'_>,
) -> Result<Vec<(String, String)>, String> {
    let timelines = (0..deck.slides.len())
        .map(|i| SlideTimeline::read(deck, i))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let rests = slides
        .iter()
        .zip(&timelines)
        .enumerate()
        .map(|(i, (rendered, timeline))| {
            // As the outgoing side of the change into the next slide too (a morph by word or letter).
            let drawing = match timelines.get(i + 1) {
                Some(next) => timeline.drawing_into(options, next),
                None => timeline.drawing(options),
            };
            if drawing.text_ranges != options.text_ranges
                || drawing.text_units != options.text_units
                || drawing.graphic_parts != options.graphic_parts
            {
                render_slide(deck, i, &drawing)
                    .map(Frame::at_rest)
                    .map_err(|e| format!("slide {}: {e}", i + 1))
            } else {
                Ok(Frame::at_rest(rendered.clone()))
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let picture = |i: usize| SlidePicture {
        rest: &rests[i],
        timeline: &timelines[i],
    };
    let redraws: Vec<SlideRedraw<'_>> = (0..timelines.len())
        .map(|i| SlideRedraw {
            deck,
            index: i,
            options: timelines[i].drawing(options),
        })
        .collect();
    let mut lists = Sha256::new();
    let mut raster = Sha256::new();
    let mut next = Sha256::new();
    for position in positions(deck).map_err(|e| e.to_string())? {
        let label = format!("{position}\n");
        for h in [&mut lists, &mut raster, &mut next] {
            h.update(label.as_bytes());
        }
        let (played, next_change) = match position {
            Position::Step { slide, step, t } => {
                let at = At::step(step, t);
                (
                    play_redrawn(&rests[slide], &timelines[slide], &at, &redraws[slide]),
                    Some(format!("{:?}", timelines[slide].next_change(&at))),
                )
            }
            Position::Change { slide, t } => (
                transition_into_redrawn(
                    deck,
                    slide,
                    picture(slide - 1),
                    picture(slide),
                    t,
                    (&redraws[slide - 1], &redraws[slide]),
                ),
                None,
            ),
        };
        match played {
            Ok(played) => {
                let _ = write!(HashWriter(&mut lists), "{:?}", played.frame.list);
                match typecore_raster::render(&played.frame.list, &played.frame.faces, 1.0) {
                    Ok(pixels) => raster.update(pixels.premultiplied()),
                    Err(e) => raster.update(format!("error: {e}").as_bytes()),
                }
            }
            Err(e) => {
                lists.update(format!("error: {e}").as_bytes());
                raster.update(format!("error: {e}").as_bytes());
            }
        }
        next.update(next_change.unwrap_or_default().as_bytes());
    }
    Ok(vec![
        ("playback-display-list".into(), hex(&lists.finalize())),
        ("playback-raster".into(), hex(&raster.finalize())),
        ("playback-next-change".into(), hex(&next.finalize())),
    ])
}
