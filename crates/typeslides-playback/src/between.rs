//! The picture of a slide change at a time: the outgoing slide at the end of its last step and
//! the incoming slide at its start, composed through the incoming slide's transition. A recorded
//! stroke is whole on the outgoing slide and not started on the incoming one, whose recording
//! plays from the transition's end. A morph pairs the two slides' elements, which each slide's
//! timeline holds.

use typeslides_model::deck::Deck;

use crate::morph::morph;
use crate::redraw::Redraw;
use crate::transition::{Transition, TransitionKind, transition};
use crate::{At, Frame, PlaybackError, Played, SlideTimeline, last_position, played};

/// A slide as the playback holds it: its picture at rest and its timeline.
#[derive(Clone, Copy, Debug)]
pub struct SlidePicture<'a> {
    pub rest: &'a Frame,
    pub timeline: &'a SlideTimeline,
}

/// The change into the slide at `index` of `deck`, `t` ms into the incoming slide's
/// transition: `from` (the slide before it) at the end of its last step, composed with `into`
/// at its first step's start. What either slide or the transition draws approximately is
/// listed in the answer.
///
/// # Errors
///
/// [`PlaybackError::NoTransition`] when the slide states no transition (it shows at once);
/// [`PlaybackError::NoSlide`] when the deck has no slide at `index`; the errors of [`play`] and
/// [`transition`].
pub fn transition_into(
    deck: &Deck,
    index: usize,
    from: SlidePicture<'_>,
    into: SlidePicture<'_>,
    t: u32,
) -> Result<Played, PlaybackError> {
    changed(deck, index, (from, None), (into, None), t)
}

/// [`transition_into`] with each slide's elements whose colours or text format its position
/// changes drawn again, `from` by `redraw.0` and `into` by `redraw.1` ([`crate::play_redrawn`]).
///
/// # Errors
///
/// The errors of [`transition_into`] and of [`crate::Redrawing::element`].
pub fn transition_into_redrawn(
    deck: &Deck,
    index: usize,
    from: SlidePicture<'_>,
    into: SlidePicture<'_>,
    t: u32,
    redraw: (&dyn Redraw, &dyn Redraw),
) -> Result<Played, PlaybackError> {
    changed(
        deck,
        index,
        (from, Some(redraw.0)),
        (into, Some(redraw.1)),
        t,
    )
}

fn changed(
    deck: &Deck,
    index: usize,
    (from, from_redraw): (SlidePicture<'_>, Option<&dyn Redraw>),
    (into, into_redraw): (SlidePicture<'_>, Option<&dyn Redraw>),
    t: u32,
) -> Result<Played, PlaybackError> {
    let slide = deck
        .slides
        .get(index)
        .ok_or(PlaybackError::NoSlide(index))?;
    let kind = Transition::into_slide(deck, slide).ok_or(PlaybackError::NoTransition(index))?;
    composed((from, from_redraw), (into, into_redraw), &kind, t)
}

/// The change from `from` to `into` drawn through `kind`, `t` ms into it: [`transition_into`]
/// with the transition given, as when a `p:random` slide is drawn through each transition
/// PowerPoint may pick for it ([`Transition::choices`]). With `redraw`, each slide's elements
/// whose colours or text format its position changes are drawn again, as
/// [`transition_into_redrawn`] does.
///
/// # Errors
///
/// The errors of [`transition_into_redrawn`].
pub fn transition_into_as(
    from: SlidePicture<'_>,
    into: SlidePicture<'_>,
    kind: &Transition,
    t: u32,
    redraw: Option<(&dyn Redraw, &dyn Redraw)>,
) -> Result<Played, PlaybackError> {
    composed(
        (from, redraw.map(|r| r.0)),
        (into, redraw.map(|r| r.1)),
        kind,
        t,
    )
}

fn composed(
    (from, from_redraw): (SlidePicture<'_>, Option<&dyn Redraw>),
    (into, into_redraw): (SlidePicture<'_>, Option<&dyn Redraw>),
    kind: &Transition,
    t: u32,
) -> Result<Played, PlaybackError> {
    let kind = *kind;
    let mut outgoing = played(
        from.rest,
        from.timeline,
        &last_position(from.timeline),
        from_redraw,
    )?;
    let incoming = played(
        into.rest,
        into.timeline,
        &At::step(0, 0).with_recorded(0),
        into_redraw,
    )?;
    let mut played = match kind.kind {
        TransitionKind::Morph(option) => {
            let u = if kind.duration == 0 {
                1.0
            } else {
                f64::from(t) / f64::from(kind.duration)
            };
            morph(
                &outgoing.frame,
                &incoming.frame,
                (&from.timeline.elements, &into.timeline.elements),
                option,
                u,
            )?
        }
        _ => transition(&outgoing.frame, &incoming.frame, &kind, t)?,
    };
    outgoing.approximated.extend(incoming.approximated);
    outgoing.skipped.extend(incoming.skipped);
    outgoing.approximated.extend(played.approximated);
    played.approximated = outgoing.approximated;
    played.skipped = outgoing.skipped;
    Ok(played)
}
