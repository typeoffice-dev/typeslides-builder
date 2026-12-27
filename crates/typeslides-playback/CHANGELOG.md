# Changelog

The embedding API of `typeslides-playback` (the crate documentation's 「Embedding API」,
`docs/design/embedding.md`) and every breaking change to it. Versions follow the workspace's.

## Unreleased

### Added

- The embedding API declared: `ShowPlan`, `Position`, `Input`, `SlideTimeline`, `Timelines`, `At`,
  `play` and `transition`.
- `At::course` and `Route::at`: what has come on the slide shown (the next clicks, the clicks on its
  shapes, its media's events), which effects that wait for it start and end with. A `Route` keeps it
  and answers the `At` to draw.
- `ShowPlan::take_cues` and `MediaClock::cue`: the steps, trigger clicks, next clicks and steps back
  the media follows, each with how long ago it happened. The media of a step the show comes to after
  its start (`MediaCue::Stands`) plays from where it has come by then.
- `TriggerEvent::MediaBegan` and `TriggerEvent::MediaEnded`, which `MediaClock` sends as the time node
  of a sound or a video starts and ends.
- `MediaClock::pressed`: a person's press on a medium that started its trigger sequence, which lets
  the sequence's first call play a medium at an address on the web. `MediaClock::waiting` and
  `MediaClock::waits`: the media at web addresses the deck started and nobody pressed yet.
- `MediaObject::ends`: the events that end a sound's or a video's time node (`MediaEnds`).
- `MediaCall::End`: ends the node of a sound or a video with it, as a recorded stop does.
- `MediaCall::PlayFromBookmark`: a command that plays a sound or a video from one of its bookmarks
  (`playFromBookmark(name)`). `MediaCall` is no longer `Copy`.
- `At::recorded`: how far the slide's recording has played. A literal `At` states it, or takes it
  from `At::step` (`None`, every recorded stroke whole). `SlideTimeline::with_recorded_ink` and
  `Timelines::set_recorded` draw a slide's recorded strokes along the times they were drawn at.
- `SlideSummary::awaits_input`: whether something of the slide waits for an input on a shape.
- `transition::stated_duration` and `TransitionSound::of`: how long a slide's `p:transition` says it
  lasts and what it does to sound, read without the rest of the slide.
- `narration_end`: when a slide's narration ends, by its file's length and its trims.
- `SlideSound::effect_sounds` holds the sounds of the layout's and the master's effects too, named by their
  relationship after `layout:` and `master:`; the calls of a timeline name them the same way.
- `transition::stated` and `Transition::into_slide`: the transition a slide comes in by, its own, else its
  layout's, else its master's.
- `TransitionKind::Planes`: the transitions that lay the slides on planes before a camera, with their
  options; they left `TransitionKind::Fitted`.
- The twelve `p15:prstTrans` presets are `Sheet` in `TransitionKind::Fitted`, which names the preset
  and how it is mirrored; `Leave` and `Curtains` left it.
- `TransitionKind::Mosaic`: the transitions that change a slide piece by piece, the glitter, the vortex
  and the shred; they left `TransitionKind::Fitted`, whose `Cells` is now `Honeycomb` alone.
- `TransitionKind::Ripple`: the ripple, from the slide's middle or to a corner; it left
  `TransitionKind::Fitted`.
- `has_motion` and `advances_after`: whether a slide has animations or a transition, its own, its
  layout's or its master's, and after how long its own transition moves on by itself.
- The bounce a behaviour ends with (`p14:bounceEnd`) is played.
- An effect on a shape's background (`p:bg`) plays on the shape's fill and line and leaves its words. A
  frame at rest holds them apart when it is drawn as `SlideTimeline::drawing` asks.
- A range of characters (`p:charRg`) plays line by line, each line about its own middle; one that ends
  before it starts is the whole text, and one with no character plays nothing.
- A morph pairs the lines and curves of two outlines as PowerPoint does, opens a hole only one of them
  has, and mixes shapes of several figures or paths. `Played::approximated` no longer names a morph
  between outlines of different elements.
- `ShowPlan::timeline` and `Timelines::planned`: a slide's timeline that shares with the show what is read
  of the slide as things come on it, so a position is read once for both.

### Changed

- A sound or a video at an `http` or `https` address starts only by a person's press on it
  (`MediaClock::toggle`, `MediaClock::pressed`), one play a press. A call of the deck leaves it
  waiting, with no `PlayerCommand::Start`, and answers the begin and the end of its node, so what
  follows the medium goes on. A transition's, a hyperlink's or an effect's sound at such an address
  does not play.
- `At` has the field `course`. A literal takes the other fields from `At::step`; without a course a
  position draws as before.
- `ShowPlan::fire` takes the position and the `Route` instead of the slide and the trigger sequences
  played, and answers whether a sequence takes the input (`Heard`). The route keeps the trigger
  sequences: `ShowPlan::click_shape`, `ShowPlan::elapse_triggers` and `ShowPlan::recorded_triggers`
  are gone, and `Input::Elapsed` replays what was recorded.
- `ShowPlan::wake` takes the `Route`.
- `Input::Back` takes back the step the show stands in alone: the step before it stands at its end, and
  one that has none plays on where a `Route` knows when it started.
- `MediaCall::Stop` silences a sound or a video, whose node lasts until it would have played out:
  `TriggerEvent::MediaEnded` comes then. `TriggerEvent::MediaStopped` is gone.
- `MediaClock::step` no longer stops what a later step had started; `MediaCue::TakenBack`, given to
  `MediaClock::cue`, does.
- `SlideSummary::recorded_triggers` is gone; `SlideSummary::step_ends` holds an entry for step 0 of a
  slide without effects, `Some(0)`.
- `SlideTimeline` holds the slide's `p:timing`: a crate that shares one between threads states
  `#![recursion_limit = "256"]`, as one that shares a `Deck` does.
- `formula::Inputs` holds the `Measures` of the shape at rest (`#ppt_x`) and as the behaviour begins
  (`ppt_x`).

### Fixed

- A zoom and a warp that state no `dir` go outwards, the default PowerPoint leaves out as it saves.
- An exit by movement, turn or size leaves from where the shape stands. A behaviour that states no
  start begins at the value the shape has then, one that adds keeps what others set, and a motion path
  is measured from where the shape rests. `Played::approximated` names a shape on which too many
  changes play together to tell where each begins.
- A slide with an effect on a paragraph, a word or a letter of a shape that has an outer shadow, a
  perspective preset shadow or a reflection is drawn. The shadow, the reflection and the glow of the
  shape stand whole and in place while its parts come, go and move.
