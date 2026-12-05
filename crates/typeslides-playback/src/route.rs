//! What a running show remembers of the way it came (`docs/design/playback.md`,
//! 「슬라이드의 진행」): the custom show a link started, where that show returns to, and the slide viewed
//! before the one shown. The plan itself stays a function of the deck; a viewer owns one
//! [`Route`] per running show and passes it to [`ShowPlan::next_routed`] with every input.
//!
//! Bound: a route holds one custom show's slide list (at most the deck's slides) and two
//! positions; it is dropped when the show ends.

use typecore_draw::Jump;
use typeslides_render::CUSTOM_SHOW;

use crate::show::{Input, Position, ShowPlan};

/// A custom show being played from a link.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CustomRun {
    /// The slides it plays, by deck index.
    slides: Vec<usize>,
    /// Where the show goes once the custom show ends: the position the link was followed from,
    /// settled; `None` when the show ends with it.
    back: Option<Position>,
}

/// The way a running show came: the custom show playing and the slide viewed before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Route {
    custom: Option<CustomRun>,
    last_viewed: Option<usize>,
}

impl Route {
    /// A route for a show that has just started.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The slide viewed before the one shown, by deck index.
    #[must_use]
    pub fn last_viewed(&self) -> Option<usize> {
        self.last_viewed
    }

    /// The show moved off slide `slide` by a way [`ShowPlan::next_routed`] did not see (a
    /// viewer stepping slide by slide): it becomes the last slide viewed.
    pub fn left(&mut self, slide: usize) {
        self.last_viewed = Some(slide);
    }

    /// The slides of the custom show playing, by deck index; `None` in the show's own order.
    #[must_use]
    pub fn custom_show(&self) -> Option<&[usize]> {
        self.custom.as_ref().map(|c| c.slides.as_slice())
    }
}

/// The slide a position shows.
fn slide_of(at: &Position) -> Option<usize> {
    match at {
        Position::Step { slide, .. } | Position::Transition { slide, .. } => Some(*slide),
        Position::End => None,
    }
}

impl ShowPlan {
    /// Where `input` moves the show from `at`, `route` remembering the way: a custom show a
    /// link started plays its own slides, then returns to the position the link was followed
    /// from (`return=true`) or ends the show; the last slide viewed is the slide shown before
    /// the current one, however the show reached it.
    pub fn next_routed(&self, at: &Position, route: &mut Route, input: Input) -> Position {
        let from = slide_of(at);
        let to = self.routed(at, route, input, from);
        let reached = slide_of(&to);
        if reached != from
            && let Some(from) = from
        {
            route.last_viewed = Some(from);
        }
        if to == Position::End {
            route.custom = None;
        }
        to
    }

    fn routed(
        &self,
        at: &Position,
        route: &mut Route,
        input: Input,
        from: Option<usize>,
    ) -> Position {
        match input {
            Input::Jump(Jump::Product {
                kind: CUSTOM_SHOW,
                id,
                back,
            }) => {
                let Some(&first) = self.custom_show(id).and_then(|s| s.first()) else {
                    return at.clone();
                };
                let slides = self
                    .custom_show(id)
                    .map(<[usize]>::to_vec)
                    .unwrap_or_default();
                route.custom = Some(CustomRun {
                    slides,
                    back: back.then(|| self.settled(at)),
                });
                self.next(at, Input::Go(first))
            }
            Input::Jump(Jump::LastViewed) => match route.last_viewed {
                Some(slide) => {
                    if route
                        .custom
                        .as_ref()
                        .is_some_and(|c| !c.slides.contains(&slide))
                    {
                        route.custom = None;
                    }
                    self.next(at, Input::Go(slide))
                }
                None => at.clone(),
            },
            Input::Jump(
                Jump::Part(_) | Jump::First | Jump::Last | Jump::End | Jump::Product { .. },
            )
            | Input::Go(_) => {
                route.custom = None;
                self.next(at, input)
            }
            Input::Jump(Jump::Next) => match (from, &route.custom) {
                (Some(slide), Some(run)) if run.slides.contains(&slide) => {
                    self.custom_after(at, route, slide)
                }
                _ => self.next(at, input),
            },
            Input::Jump(Jump::Previous) => match (from, &route.custom) {
                (Some(slide), Some(run)) if run.slides.contains(&slide) => {
                    self.custom_before(at, route, slide)
                }
                _ => self.next(at, input),
            },
            Input::Click | Input::Back | Input::Elapsed(_) => {
                let moved = self.next(at, input);
                let Some(slide) = from else {
                    return moved;
                };
                let in_run = route
                    .custom
                    .as_ref()
                    .is_some_and(|c| c.slides.contains(&slide));
                // Within a slide (a step, a transition ending) the plan's own move stands; a
                // move off a custom show's slide follows the custom show instead.
                if !in_run || slide_of(&moved) == Some(slide) {
                    return moved;
                }
                if input == Input::Back {
                    self.custom_before(at, route, slide)
                } else {
                    self.custom_after(at, route, slide)
                }
            }
        }
    }

    /// The custom show's slide after `slide`, or its end: the position it returns to, or the
    /// end of the show.
    fn custom_after(&self, at: &Position, route: &mut Route, slide: usize) -> Position {
        let Some(run) = route.custom.as_ref() else {
            return self.next(at, Input::Jump(Jump::Next));
        };
        let next = run
            .slides
            .iter()
            .position(|&s| s == slide)
            .and_then(|i| run.slides.get(i + 1).copied());
        match next {
            Some(next) => self.next(at, Input::Go(next)),
            None => {
                let back = run.back.clone();
                route.custom = None;
                back.unwrap_or(Position::End)
            }
        }
    }

    /// The custom show's slide before `slide` at its end; on its first slide the show stays
    /// where it is, as PowerPoint 16.114's does.
    fn custom_before(&self, at: &Position, route: &mut Route, slide: usize) -> Position {
        let Some(run) = route.custom.as_ref() else {
            return self.next(at, Input::Back);
        };
        let previous = run
            .slides
            .iter()
            .position(|&s| s == slide)
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| run.slides.get(i).copied());
        match previous {
            Some(previous) => self.ended(previous),
            None => at.clone(),
        }
    }

    /// `at` with its step settled: where a show returns to after a custom show.
    fn settled(&self, at: &Position) -> Position {
        match *at {
            Position::Step {
                slide, step, shown, ..
            } => Position::Step {
                slide,
                step,
                t: self.step_settles(slide, step),
                shown,
            },
            Position::Transition { slide, .. } => Position::Step {
                slide,
                step: 0,
                t: self.step_settles(slide, 0),
                shown: 0,
            },
            Position::End => Position::End,
        }
    }

    /// Slide `slide` at the end of its last step.
    fn ended(&self, slide: usize) -> Position {
        let step = self
            .slide(slide)
            .map_or(0, |s| s.step_ends.len().max(1) - 1);
        Position::Step {
            slide,
            step,
            t: self.step_settles(slide, step),
            shown: 0,
        }
    }

    fn step_settles(&self, slide: usize, step: usize) -> u32 {
        self.slide(slide)
            .and_then(|s| s.step_ends.get(step).copied().flatten())
            .unwrap_or(0)
    }
}
