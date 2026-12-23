//! What a running show remembers of the way it came (`docs/design/playback.md`,
//! 「슬라이드의 진행」, 「슬라이드에서 일어난 일」): the custom show a link started, where that show
//! returns to, the slide viewed before the one shown, and what has come on the slide shown. The
//! plan itself stays a function of the deck; a viewer owns one [`Route`] per running show and
//! passes it to [`ShowPlan::next_routed`] and [`ShowPlan::fire`] with every input.
//!
//! Bound: a route holds one custom show's slide list (as long as the show lists slides), two
//! positions and the slide shown; it is dropped when the show ends. Only an order that lists a
//! slide twice is copied into a run, once per jump.

use typecore_draw::Jump;
use typeslides_render::CUSTOM_SHOW;

use crate::course::Course;
use crate::show::{Input, Move, Position, ShowPlan};
use crate::stage::Stage;
use crate::state::{At, TriggerAt};

/// A custom show being played from a link.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CustomRun {
    /// The slides it plays, by deck index, a slide listed as often as it plays.
    slides: Vec<usize>,
    /// The place in `slides` of the slide shown: a slide the show lists twice is played twice,
    /// in its places (PowerPoint 16.114, measured).
    at: usize,
    /// Where the show goes once the custom show ends: the position the link was followed from,
    /// settled; `None` when the show ends with it.
    back: Option<Position>,
    /// The run is the show's own order, which lists a slide more than once (show settings
    /// playing a custom show that does): past its end the show starts again when it loops.
    own: bool,
}

impl CustomRun {
    /// The place in the run of `slide`, the slide shown: the place the run stands at when it
    /// lists `slide` there, else the first place that lists it.
    fn place_of(&self, slide: usize) -> usize {
        if self.slides.get(self.at) == Some(&slide) {
            return self.at;
        }
        self.slides
            .iter()
            .position(|&s| s == slide)
            .unwrap_or(self.at)
    }
}

/// The way a running show came: the custom show playing, the slide viewed before, and what the
/// slide shown has started and heard.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Route {
    custom: Option<CustomRun>,
    last_viewed: Option<usize>,
    stage: Option<Stage>,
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

    /// Where the timeline of the slide shown stands at the position `at` this route led to: its
    /// step, the trigger sequences it has started, what has come on it and how far its recording
    /// has played. `None` while no slide stands (a transition, the show's end).
    #[must_use]
    pub fn at(&self, at: &Position) -> Option<At> {
        let Position::Step {
            slide,
            step,
            t,
            shown,
        } = *at
        else {
            return None;
        };
        let course = match self.stage.as_ref().filter(|stage| stage.slide() == slide) {
            Some(stage) => stage.course_at(step, t, shown),
            None => Course::standing(step, t, shown),
        };
        let triggers = course
            .triggers
            .iter()
            .filter_map(|(sequence, runs)| {
                Some(TriggerAt {
                    sequence: *sequence,
                    click: runs.len().checked_sub(1)?,
                    t: runs.last()?.since(shown)? as u32,
                })
            })
            .collect();
        Some(At {
            step,
            t,
            triggers,
            course: Some(course),
            recorded: Some(shown),
        })
    }

    pub(crate) fn stage(&self) -> Option<&Stage> {
        self.stage.as_ref()
    }

    pub(crate) fn take_stage(&mut self) -> Option<Stage> {
        self.stage.take()
    }

    pub(crate) fn keep(&mut self, stage: Stage) {
        self.stage = Some(stage);
    }
}

impl ShowPlan {
    /// Where `input` moves the show from `at`, `route` remembering the way: a custom show a
    /// link started plays its own slides, then returns to the position the link was followed
    /// from (`return=true`) or ends the show; the last slide viewed is the slide shown before
    /// the current one, however the show reached it.
    pub fn next_routed(&self, at: &Position, route: &mut Route, input: Input) -> Position {
        let from = at.slide();
        let mut stage = self.stage(at, route.take_stage());
        let to = self.routed(at, route, &mut stage, input, from);
        if to.slide() != from
            && let Some(from) = from
        {
            route.last_viewed = Some(from);
        }
        if to == Position::End {
            route.custom = None;
        }
        // The slide the show came to by another way than its own steps is stood on anew.
        route.stage = stage.filter(|stage| stage.position() == to);
        to
    }

    fn routed(
        &self,
        at: &Position,
        route: &mut Route,
        stage: &mut Option<Stage>,
        input: Input,
        from: Option<usize>,
    ) -> Position {
        if route.custom.is_none() {
            route.custom = self.own_run(from, false);
        }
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
                    at: 0,
                    own: false,
                    back: back.then(|| self.settled(at)),
                });
                self.go(at, first)
            }
            Input::Jump(Jump::LastViewed) => match route.last_viewed {
                Some(slide) => {
                    if let Some(run) = route.custom.as_mut() {
                        match run.slides.iter().position(|&s| s == slide) {
                            Some(i) => run.at = i,
                            None => route.custom = None,
                        }
                    }
                    self.go(at, slide)
                }
                None => at.clone(),
            },
            Input::Go(slide) => {
                let to = self.go(at, slide);
                route.custom = self.own_run(to.slide(), false);
                to
            }
            Input::Jump(
                jump
                @ (Jump::Part(_) | Jump::First | Jump::Last | Jump::End | Jump::Product { .. }),
            ) => {
                let to = self.jump(at, jump);
                route.custom = self.own_run(to.slide(), jump == Jump::Last);
                to
            }
            Input::Jump(jump @ (Jump::Next | Jump::Previous)) => match (from, &route.custom) {
                (Some(slide), Some(run)) if run.slides.contains(&slide) => match jump {
                    Jump::Next => self.custom_after(at, route, slide),
                    _ => self.custom_before(at, route, slide),
                },
                _ => self.jump(at, jump),
            },
            Input::Click | Input::Back | Input::Elapsed(_) => {
                let in_run = from.is_some_and(|slide| {
                    route
                        .custom
                        .as_ref()
                        .is_some_and(|c| c.slides.contains(&slide))
                });
                // A move within a slide (a step, a transition ending) is the plan's; a move off a
                // custom show's slide follows the custom show instead, even to the same slide.
                let moved = self.moved(at, stage, input);
                if !matches!(moved, Move::Within(_)) {
                    *stage = None;
                }
                match moved {
                    Move::Within(to) => to,
                    Move::Leave(slide) if in_run => self.custom_after(at, route, slide),
                    Move::Back(slide, _) if in_run => self.custom_before(at, route, slide),
                    Move::Leave(slide) => self.leave(slide),
                    Move::Back(_, to) => to,
                }
            }
        }
    }

    /// The custom show's slide after `slide`, or its end: the position it returns to, or the
    /// end of the show.
    fn custom_after(&self, at: &Position, route: &mut Route, slide: usize) -> Position {
        let Some(run) = route.custom.as_mut() else {
            return self.leave(slide);
        };
        let here = run.place_of(slide);
        match run.slides.get(here + 1).copied() {
            Some(next) => {
                run.at = here + 1;
                self.go(at, next)
            }
            None if run.own && self.looping() => match run.slides.first().copied() {
                Some(first) => {
                    run.at = 0;
                    self.go(at, first)
                }
                None => Position::End,
            },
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
        let Some(run) = route.custom.as_mut() else {
            return at.clone();
        };
        let here = run.place_of(slide);
        match here.checked_sub(1) {
            Some(i) => {
                run.at = i;
                self.last_of(run.slides[i])
            }
            None => at.clone(),
        }
    }

    /// The show's own order as a run standing on `slide` (its last place when `last`, else its
    /// first), when the order lists a slide more than once: the slide after a slide is then
    /// read from the place the show stands at, not from the slide. `None` for an order that
    /// lists each slide once, which the plan follows by itself.
    fn own_run(&self, slide: Option<usize>, last: bool) -> Option<CustomRun> {
        if !self.repeats() {
            return None;
        }
        let order = self.order();
        let at = slide.and_then(|slide| match last {
            true => order.iter().rposition(|&s| s == slide),
            false => order.iter().position(|&s| s == slide),
        });
        Some(CustomRun {
            slides: order.to_vec(),
            at: at.unwrap_or(0),
            back: None,
            own: true,
        })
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

    fn step_settles(&self, slide: usize, step: usize) -> u32 {
        self.slide(slide).map_or(0, |s| s.settles(step))
    }
}
