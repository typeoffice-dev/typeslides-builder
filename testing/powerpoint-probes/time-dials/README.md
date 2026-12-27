# Time dials probe

Reads the clock of every node of a slide's timing tree in the movie PowerPoint for macOS exports:
how repeats, reversal, speed, acceleration, time filters, lengths, end conditions and fills act on a
behaviour, an effect, its group and its click step, what exclusive groups and pressed sequences do,
what starts and ends a node, and which attributes change nothing. `docs/design/playback.md` 「시퀀스와
단계」, 「시간 노드의 시각」, 「컨테이너의 시각」, 「끝 조건과 애니메이션 후 효과」 and 「슬라이드에서
일어난 일」 state the rules the playback takes from it.

A dial is a bar, half black and half white, that an effect turns at a steady rate: its angle in a
movie frame is the time its node has played, and the share of it that shows is what a filter leaves.
Every slide carries a clock, a dial turned 50 degrees a second by a trigger sequence of its own that a
recorded click starts 100 ms into the slide. The clock gives the slide's time of a frame, and its
turning proves that PowerPoint kept the slide's timing.

```bash
python3 -I containers.py <work-dir>/containers-first.pptx first
../playback/run.sh <work-dir>/containers-first.pptx <work-dir>/containers-first.mp4
python3 -I read.py <work-dir>/containers-first.mp4 <work-dir>/containers-first.json
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
`read.py` needs numpy, ffmpeg and ffprobe. Each script writes its deck and, beside it, the JSON file
`read.py` takes; `python3 -I <script>` names its arguments. Angles read to 0.1 degrees and times to a
frame, 33 ms. What a recorded click starts at 100 ms stands at 100 ms on the clock; the main sequence
runs one frame ahead of it.

## Results

PowerPoint 16.114 (build 16.114.26101123), movie export.

### Containers

`containers.py <out> first`. A turn of 100 degrees in 1000 ms begins 500 ms into its effect, so a play
of an effect, a group or a click step lasts 1500 ms. Each attribute stands on one level at a time;
times count from the click step's start.

| Slide | Stated | On the behaviour | On the effect or the group | On the click step |
| --- | --- | --- | --- | --- |
| `repeat` | `repeatCount="2500"` | plays without a pause until 3000, stands at 50 | each play rests 500 first; ends at 3750 at 25 | the same |
| `repeat-duration` | `repeatDur="3700"` | ends at 4200 at 70 | ends at 3700 at 20 | the same |
| `reverse` | `autoRev="1"` | back to 0 from 1500 to 2500 | the same | at 0 from the turn on |
| `reverse-repeat` | both, 1.5 plays | forwards again at 2500, stands at 100 | forwards again at 3500, stands at 100 | the same times, at 0 between the forward halves and after the last |
| `half-speed` | `spd="50000"` | turns from 500 to 2500 | turns from 1000 to 3000 | the same |
| `double-speed` | `spd="200000"` | turns from 500 to 1000 | turns from 250 to 750 | the same |
| `backwards` | `spd="-100000"` | from 100 to 0, stands at 0 | never turns | never turns |
| `acceleration` | `accel="50000"` | the raised cosine over the turn | over the 1500 of the play, the rest included: starts at 750 | the same |
| `both-accelerations` | `accel="30000" decel="50000"` | the raised cosine over the turn | over the play | the same |
| `filter` | `tmFilter="0,0; .5,1; 1,0"` | to 100 at 1000, back to 0 at 1500, stands at 0 | starts at 250, 100 at 750, back through 0 at 1250 to -50, stands at 100 from the end | the same |
| `short` | `dur="800"` | | stands at 30 | the same |
| `long` | `dur="2500"` | | stands at 100 | the same |
| `long-repeat` | `dur="2000"`, twice | | 100 until 2000, then the second play | the same |
| `removed` | twice, `fill="remove"` | 0 after 2500 | 0 after 3000 | the same |

- A node's own speed leaves its own delay alone and scales its children's: an effect delayed by 1000
  at 200 % turns from 1250, its group delayed by 1000 at 200 % from 750, and at 50 % they turn from
  2000 and 3000 (`delays`).
- The group's repeats, reversal, speed and acceleration do the same in the main sequence as in a
  trigger sequence (`main-levels`).

`containers.py <out> second` states attributes on two levels at once, or several on one. Each level
acts on the whole run of the one below it.

- Repeats multiply: two on two levels play four times, each play with its rest of 500, the repeats of
  the behaviour alone without one (`repeat-repeat`).
- A reversal inside a repeat plays forwards and back every time; a repeat inside a reversal plays all
  its plays, then all of them back (`repeat-reverse`).
- A behaviour that time running in reverse has taken back to its start ends there, and plays again only
  once the container turns again. Reversed on the effect and on its group, the dial is back at 0 at
  2500, stands there until 4500, though the group's backward half first plays the effect forwards, and
  goes from 100 to 0 until 5500 (`reverse-reverse` A).
- A click step that reverses shows 0 in its backward half, whatever its group does (`reverse-reverse`
  C).
- Speeds multiply: 200 % under 50 % turns at the stated pace, 50 % under 50 % from 2000 to 6000
  (`speed-speed`). A reversal and a repeat of the same node run at its speed (`speed-repeat`,
  `speed-reverse`).
- Accelerations ease one after the other: with 50 % on the effect and on its group the dial turns from
  940 to 1500, with 50 % on the behaviour and its effect it eases its own turn inside the effect's
  (`acceleration-*`).
- A time filter maps the time its parent's filter leaves. While a filter of any container above it plays
  back, a dial goes on below 0 to -50, as far as its start lies into its effect (`filter-filter` A and C,
  `filter-others`); a behaviour with a filter of its own never leaves that filter's points (B). With a
  reversal beside the filter the backward half leaves the dial at 0 (D).
- `dur` cuts or lengthens each play, and the repeats and the reversal count that length: `dur="800"`
  twice stands at 30, `dur="2000"` with a reversal holds 100 from 1500 to 2500 and is back at 0 at 3500
  (`length-repeat`, `length-reverse`). A group's `dur="2200"` stops the second play of its effect at
  20 and its reversal at 30, where they stand.
- What a repeat until the next click leaves is under 「End conditions」 (`until-next` records a click
  after which every dial stands at 0, inside a rest).

`containers.py <out> third` puts the attributes on click steps of the main sequence, and folds other
kinds of behaviour back.

- A click step of the main sequence repeats, reverses, runs at its speed and accelerates as one of a
  trigger sequence does (`main-steps-first`, `main-steps-second`). Where no click is recorded the export
  plans when each later step starts: after the lengths of the steps before it, with one equal gap before
  each step and one after the last that together fill the slide's time. A length counts the step's repeats
  and its reversal, but not its `spd`.
- While the time filter of an effect plays back past the start of a `p:anim` of the rotation, of one of
  `ppt_x` and of a motion path, each goes on past its first value the other way (`folded-kinds`); a
  reversal stops at it (`reversed-kinds`). At the effect's end each stands at its last value.

`containers.py <out> fourth` turns a dial from 40 to 140 degrees, beginning 500 ms into its effect
(`start-one`), adds a turn from 200 to 300 after it (`start-two`), and fades a dial in (`start-fade`):
values that start elsewhere than the dial rests, at 0 and whole.

- A behaviour shows nothing of itself before its start, in the first play as in the next one of a
  repeat: the dial rests at 0, and whole, for the 500 before it.
- One that a reversal of its effect or of its group has taken back to its start gives way as well: the
  dial stands at 0, not at 40, and the faded one is whole again.
- While a filter plays the effect back past the start of a behaviour, the turn goes on below its first
  value, and starts over from it after each whole play: the second turn falls from 200 to 100, and from
  200 again. A fade shows nothing of the shape there. At the effect's end each stands at its last value.
- Such a filter on one level and a reversal on another make the export compute without an end, so no
  deck of the probe holds the two together.

### Exclusive groups

`exclusive.py`. A `p:excl` beside the main sequence holds the turns of the dials A and B, 50 degrees
a second each, while the main sequence turns C; the slides named `par-` hold the same steps in a
`p:par`.

- The start of a step ends the step that plays, by a delay (`excl-timed`) as by a click
  (`excl-clicks`): A stands where B's start finds it, and does not go on when B ends. Three steps
  end each other in turn (`excl-three`). In a `p:par` both turn side by side.
- The stopped step keeps its value with `hold` and `freeze` and loses it with `remove`, as a step
  that ends by itself does.
- A click on the shape of a step that plays starts it again from its beginning (`par-again`).
- A click that comes when no step of the group plays any more starts nothing, neither a step that has
  played (`excl-again`, `excl-twice`, `par-twice`) nor one that has not (the first click on B's shape
  in the slides `-twice`): the group has ended with its last step.
- Delays count from the group's own start (`excl-late`). The main sequence goes on throughout.

`exclusive.py <out> again` clicks on steps that have played.

- `dur="indefinite"` on the group keeps it going after its last step: every click then plays its step,
  one that has played as well (`excl-open`, `par-open`, `restarts-open`). A group that states none ends
  with the last step that plays: a click on a step that ended starts it again only while another one
  plays (`restarts`, whose seventh dial turns until 6000; `excl-ended`, `par-ended`).
- In a `p:excl` a click on a step another one has stopped starts it from its beginning and stops that
  other one (`excl-back`). In a `p:par` both go on, and a click on the step that plays starts it anew
  (`par-back`).
- A step's `restart` says what a click does while it plays: `always`, and none stated, start it anew,
  `whenNotActive` lets it play on; both start it again after its end. `never` plays it once.

### Sequences

`sequences.py`. Trigger sequences and later steps that do not wait for a click.

- A step after the first that states a delay starts by itself that long after the end of the step
  before it, in the main sequence and in a trigger sequence alike: with 1000 a step, delays of 0 and 500
  start the second at 1000 and the third at 2500 (`timed-steps`, `timed-steps-trigger`). The step after
  them that waits for a click waits for one of its own.
- `restart` of a trigger sequence says what a click on its shape does (`pressed-during`,
  `pressed-after`, and with a second step that waits for a click, `-two`):

| `restart` | While a step plays | After a step that is not the last | After the last step |
| --- | --- | --- | --- |
| `whenNotActive`, PowerPoint's own | takes it to its end and starts the next; the last is taken to its end | starts the next | starts the first again |
| `always`, or none | starts the first step again | starts the first step again | starts the first again |
| `never` | as `whenNotActive` | as `whenNotActive` | nothing |

- The children of a `p:par` beside the main sequence that wait for a click follow their own `restart`,
  as those of an exclusive group do (`pressed-children`).

`sequences.py <out> moves` records next and previous clicks on a main sequence whose first step starts
with the slide.

- The sequence says what a next click makes of the step it finds playing (`next-during` and its
  variants):

| `nextAc` | `concurrent` | The step that plays |
| --- | --- | --- |
| `seek`, PowerPoint's own | `1`, `0` | stands at its end at once |
| `none` | `1` | plays on to its end beside the next one |
| `none`, or none stated | `0`, or none stated | stops where it stands |

- A previous click takes back the step the sequence stands in, playing (`back-during`) or ended
  (`back-after`): what it changed goes, and the steps before it stand at their ends. A second one takes
  back the step before (`back-two`); before the first step it does nothing (`back-first`). A step that
  repeats without an end plays on through it (`back-endless`), and so does a trigger sequence
  (`back-trigger`).
- A step that states a delay starts again at once when it is taken back, not after its delay
  (`back-timed`). With `prevAc="skipTimed"` a previous click plays the last step a click started from its
  beginning and leaves the timed ones alone (`back-timed-skip`).
- In a movie a step taken back starts again by itself: at the time planned for it, or at once when that
  has passed.

### Attributes

`attributes.py`, and `attributes.py <out> last-click` for the value Microsoft's schema leaves out.

- `masterRel` of an effect's `p:subTnLst`: `nextClick` hides the shape as the next step starts,
  `sameClick` as the effect ends; without the attribute, and with `lastClick`, the shape is never
  hidden, whether or not the node states the effect's end as its start. A trigger sequence does the
  same with its own clicks.
- `ppt_c`, the colour 「어둡게」 changes, takes the fill, the outline and the text together, and every
  stop of a gradient. Without `from` it starts from black: the colour of a change over 2 s rises
  from 0 to the stated one.
- `prLst` changes nothing on a fade, a wipe or a dissolve, entering or leaving, `opacity: 0` included.
- Of a list of filters the first one PowerPoint knows plays: `nosuch(in);wipe(left)` wipes,
  `image;fade` fades. A blank before a name and one after a closing bracket count for nothing, and so
  does an entry without a name: ` fade`, `image; fade`, `image;;fade`, `wipe(left);` and
  `wipe(left) ;fade` play, `image;fade ` does not (`targets.py lists`). Letter case does not count. A filter plays only in a direction it has: `barn`,
  `barn(vertical)`, `box`, `box(vertical)`, `circle`, `diamond`, `plus`, `strips`, `strips(left)`,
  `blinds`, `blinds(in)`, `checkerboard`, `slide`, `randombar`, `wheel`, `wheel(0)`, `wipe(in)`,
  `fade(in)` and `dissolve(in)` leave their dials whole all the time, while `wedge`, which has none,
  plays (`filter-names`, by `targets.py`, a show recorded). A wipe without a direction, and an unknown filter
  alone, change nothing. The names are read as they stand: `fade ` and `wipe( left )` with blanks,
  `wipe (left)`, `wipe(left`, `wheel(04)` and `wheel(-4)` play nothing, `wedge()` plays. Each filter
  takes only its own words for a direction: `slide(fromLeft)`, `strips(downLeft)` and `diamond(out)`
  play, `slide(left)`, `slide(up)`, `wipe(fromLeft)`, `strips(leftDown)`, `checkerboard(horizontal)`,
  `randombar(across)`, `blinds(across)` and `barn(in)` do not (`targets.py names`).
- An `animEffect` without `transition` enters, and so does one with `transition="none"`.
- `syncBehavior`, `display` and `nodePh` on an effect, its behaviour or its group change nothing, and
  neither does `evtFilter` in a movie.

`attributes.py <out> ends`:

- A node of any level that states no `fill` puts its values back when it ends, even over a behaviour
  that holds: a behaviour of 2000 at 2000, an effect of `dur="2500"` at 2500.
- A filter its effect ends halfway stays at the progress it had: a fade at 50.9 % of the shape's
  opacity, a wipe at half its width, a dissolve at half its cells, leaving as entering. With
  `fill="remove"` the entering shape is gone and the leaving one whole.

`attributes.py <out> unshown`:

- An effect or a group with a `repeatCount`, with a `dur` or without, that states no `fill` keeps its
  end until its parent ends, and loses it then although the parent holds its own: beside an effect of
  5000, two plays of 1000 stand from 2000 to 5000 (`fill-none-repeats`, `fill-none-levels`). With
  `repeatDur`, `autoRev` or `spd` alone, on a behaviour, and on the click step of a trigger sequence, the
  values go at the node's own end.
- A shape whose first effect is of the class `entr` starts hidden, and stays hidden when no node sets
  its visibility, a filter that enters included; the first effect of any other class leaves it shown
  (`unshown`). `transition="none"` runs a fade, a wipe and a dissolve as entering ones, whatever the
  class of the effect (`shown-none`).

### End conditions

`ends.py`. Dials turn 50 degrees a second from the slide's start until the event the slide records at
2500, their effects ended by the condition under test.

- The next click (`onNext`) takes every effect of a step that has an end to that end, one with the
  condition too: both dials stand at 300 (`next`); `fill="remove"` takes the values back. A step in which
  a node repeats without an end has none: there an effect with the condition stops where the click finds
  it, and every other one plays on through the steps after it, a turn of 6000 to its end and a repeat to
  the end of the slide (`steps`, `repeats`, `click-past`). The condition counts when no step is left.
- In a trigger sequence `onNext` and `onPrev` stop the effect where it stands, and the effects beside it
  play on (`next-in-trigger`, `prev-in-trigger`).
- A previous click (`onPrev`) during the first step, which starts with the slide, plays the main
  sequence from its beginning again (`prev`); the trigger sequences play on.
- A click on a shape stops the node where it stands, or `delay` later, whether the condition is on an
  effect, a behaviour, a group or a click step, also in a step already passed (`click`, `click-levels`,
  `click-past` A). The shape may be the one the effect turns (`click-self`), or one whose click starts a
  sequence (`click-trigger`). A click before the node starts does not count, one as it starts does, and
  of several conditions the first ends it (`several`).
- `onMouseOver` stops the node as a click does. `onDblClick` and `onMouseOut` end nothing in the movie
  (`pointer`).
- `onStopAudio` of the slide is what an effect with 「이전 소리 중지」 raises (`stop-audio`), not a
  sound that has played out (`sound-end`). `onStopAudio` of the sound's shape is raised neither by its
  end nor by a recorded stop (`sound-events`).
- `begin` and `end` of a sound's media node are its play and its end, whether a command, a recorded
  event or its length brings them (`sound-events`, `sound-end`); what ends a silenced one is under
  「Start conditions」. A bookmark (`onMediaBookmark`) counts as the sound reaches it (`bookmark`).
- `begin` and `end`, or `onBegin` and `onEnd`, of another node count wherever the node stands: later in
  the same group (`node-later`, `node-later-on`) or in a trigger sequence (`node-in-trigger`).
- A repeat a shape's click ends stands where the click finds it (`repeats` B, 73 degrees into its
  fourth play).

### Start conditions

`starts.py`. Effects of a step that starts with the slide wait for an event; another dial turns beside
them for as long as the step plays.

- A click on the shape a node waits for starts it, its `delay` later, whether the condition is on a
  behaviour, an effect or a start group (`click-long`, `click-levels`). Once every other effect of the
  step has ended the step has, and the click starts nothing (`click-short`); a step in which nothing has
  played yet waits on (`click-alone`).
- A further click follows the effect's `restart`: `always`, and none stated, start it anew,
  `whenNotActive` only after its end, `never` not at all (`click-again`).
- An effect that waits for `onNext` or `onPrev` never starts; the next click takes the step to its end,
  with a step after it or without (`next`, `next-step`).
- `onMouseOver` starts a node as a click does; `onDblClick` and `onMouseOut` start none in the movie
  (`pointer`).
- `begin` and `end`, or `onBegin` and `onEnd`, of another node start one wherever that node stands: later
  in the same group (`node-later`, `node-later-on`) or in a trigger sequence (`node-in-trigger`).
- The beginning, a bookmark and the end of a sound's media node start effects (`sound`). A trigger
  sequence that waits for the node's end starts with it; one that waits for `onStopAudio` or `onEnd` of
  the sound's shape never does (`sound-out`, `sound-stop`).
- A sound silenced before it has played out, by a `stop` command (`sound-stop`) or by 「이전 소리 중지」
  (`sound-silenced`), falls silent at once, but its node ends when it would have played out: a sound of
  4000 started at 500 and stopped at 2000 ends at 4500. A recorded stop ends the node with the sound.
- The next click and the previous one stop a sound whose node ends on them, PowerPoint's 「재생 중지:
  클릭할 때」 (`sound-next`, `sound-prev`), and leave one whose node does not (`sound-kept`).
- What waits in a step the next click has passed never starts (`sound-next`, `sound-kept`).

### Waiting inside a step

`waits.py`. A trigger sequence turns a dial by 100 degrees in a second beside a main sequence whose first
step starts with the slide and whose second a recorded click starts at 3000.

- A trigger sequence whose start condition is a delay starts that long after the slide: with it at 0,
  1500 ms later at 1500, never at `indefinite` (`started-by-time`).
- One that waits for the show's next click (`onNext`) starts with the main sequence's next step, one that
  waits for the end of a node of the main sequence as that ends, and one that waits for the previous click
  (`onPrev`) not without a step back (`started-by-next`).
- A command of the type `verb` or `evt` in an effect draws nothing and holds nothing up: the dials the
  same effects turn start and end at their times (`commands`).
- The sound of a layout's effect is heard in the movie of a slide of that layout, from the effect's start
  at 1000 to the sound's end (`layout-sound`).
- A sequence inside an effect of a step, whose second and third steps wait for a click, is moved on by its own
  `p:nextCondLst`. With the show's next click there (`onNext`), a click at 2000 starts its second step and the main
  sequence's second step at once, and one at 3500 its third, though the main sequence has no step left (`seq-next`),
  also where everything else of the step it stands in is over by then (`seq-both`). With the click on a shape there,
  that click moves the inner sequence alone (`seq-shape`). Without conditions of its own it never leaves its first step
  (`seq-none`). A click the export plans itself moves both (`seq-planned`).
- The step it stands in has no end while one of its steps waits: the turn of 6000 beside it ran on to its end through
  every click (all but `seq-both`, whose turn lasts 500).
- A click at 500, while its first step turned, took that step to its end and started the next (`seq-early`). Where its
  first step waits as well, the first click starts that one (`seq-first`).
- With `onPrev` in its `p:prevCondLst`, a step back at 3500 took what its second step had turned away, and the click at
  5000 turned it again; the third never started (`seq-back`).
- In a second step on a click, a click at 5000, after its third step had ended, took the rest of that step to its end
  (`seq-later`). That step did not wait for a click itself: it started as the first step ended, at 1000, and one that
  is the first of its slide started with the slide (`seq-clicked`), though both state `indefinite` alone and three
  clicks were recorded. The first of those clicks started the second step of the inner sequence. A click step holding no
  sequence started with its recorded click on the same slides (at 2000 in `seq-clicked`, at 2500, the first of its
  sequence, in `seq-trigger`). Why this one starts without a click was not read.
- In the step of a trigger sequence it is moved on by the show's clicks the same way (`seq-trigger`).
- A sequence that stands among the effects of a step and holds effects alone makes PowerPoint offer a repair:
  every node on that level is a behaviour or has one among its children ([MS-OI29500] 2.1.1181, the note c on
  `tnLst`).

### Media targets

`media.py`, a deck for each argument. The pitch of a sound object rises each second, so `hear.py` tells the
place in it; its bookmarks stand at 2000 and 6000 (`two`, `six`). An effect's own sound holds one pitch for 4000.

- `playFromBookmark(six)` at 2000 takes a sound that plays to the bookmark (`seek-playing`), at 2500 plays one
  paused at 1500 on from it (`seek-paused`), and `playFromBookmark(two)` starts a silent one there (`seek-silent`).
  After the sound has played out the command plays it from the bookmark as well (`seek-ended`).
- PowerPoint offers to repair a deck with a command to a name the sound has no bookmark of: `nine`
  (`unknown`), and `TWO` for the bookmark `two` (`capitals`). The same commands with a bookmark's own name
  open as written.
- An effect's own sound plays from the effect's start to its end (`chime`), and 「이전 소리 중지」 silences
  it at once (`chime-silenced`).
- PowerPoint offers to repair a deck whose effects hold commands aimed at the sound of an effect (`p:sndTgt`,
  `sound-commands`: `stop`, `togglePause` and `playFrom`, a slide each, not read apart); `effects`, the same
  sound with no command aimed at it, opens as written. It offered the same for decks that held the forms of
  `mark-commands`, `mark-turns` and `sound-turns` together, a command and a turn aimed at a bookmark
  (`p14:bmkTgt`) and a turn aimed at an effect's sound; which of the three it refuses was not read. A bookmark
  is a target of conditions: it triggers an animation ([MS-PPTX] 2.3.1.1).

### Bounces

`bounces.py` gives behaviours a bounce at their end (`p14:bounceEnd`): turns, growths, motion paths and
places by 25 %, 50 %, 75 % and all of their length, repeated, reversed, sped up and accelerated;
`spring` turns by 1000 degrees, by every tenth and over several lengths; `courses` bounces off bent
paths, slants and changes of three values.

- With a bounce of the share `b` the behaviour is over at `1 - b` of its length, and at 1 ms when `b` is all
  of it. Repeats, a reversal, the speed and the accelerations act on that shorter play.
- The bounce comes once, from `1 - b` of the stated length to its end in unscaled time, on top of whatever the
  next plays do.
- It is the swing of a damped spring let go at the end value with the speed the change arrives at: the change by
  the shorter play, divided by `1 - accel / 2`; `decel` leaves that speed as it is.
- The damping ratio is 0.474 at no bounce, 0.4213 at 25 %, 0.3779 at 50 %, 0.35 at 75 % and 0.2887 at 100 %, on
  straight lines between. The decay starts at 1 a second and grows by `1 / (T + 1 / decay)` until what is left
  after the `T` seconds of the bounce is at most 0.00053: degrees, shares of the slide or factors of the size.
- With these the turns of 100 degrees lie within 0.03 to 0.05 degrees of the frames.
- A motion path goes at one speed by its own numbers, 0.01 of the slide's width as long as 0.01 of its height,
  around bends and on curves as well. It bounces the way it ends, across and down each with the speed it
  arrives at there: bent, slanted and closed curved paths lie 0.3 to 0.9 points from the frames in the mean.
- A place given by three values bounces by the whole change from the first to the last, whatever the speed
  of its last stretch (0.4 points; by the last stretch 4).
- Width and height of a growth each bounce by their own change.

### Where a change starts

`targets.py` states a start, an end and a distance in each way there is, in 4000 ms, a show recorded.

- A turn from 20 degrees by 90 goes from 20 to 110, as a `p:animRot` and as a `p:anim` of
  `style.rotation`. A stretch from 50 % by 150 % goes from 0.5 to 0.75 of the size: `by` is a factor of
  the start.
- Without a start a turn sets out from 0 and a stretch from the whole size. A `p:animRot` adds to the
  turn the shape stands at: to 90 or by 90, one that stands at 30 ends at 120.
- `accumulate="always"` changes nothing: a turn by 60 played twice goes from 0 to 60 both times, and with
  a reversal back to 0. Stretches, paths and `ppt_x` start over in the same way.

### Two on one property

`pairs.py` plays two behaviours of 2000 ms on one property, the second after the first, which holds, and
both at once. `pairs.py --places` does so with paths, places and sizes, starts the second halfway
through the first too, and plays paths, an entrance and an exit of one shape on clicks.

- Values of a turn count from the shape's own, as `style.rotation`, `r`, `ppt_r` and `p:animRot` alike:
  one that stands at 30 goes from 30 to 120 through 0 to 90, and `#ppt_r` is 0 (`turned-values`).
- Turns: by 60 then to 90 goes from 120 to 150, by 60 then from 10 to 40 from 70 to 100, to 60 then to 90
  from 60 to 90, from 20 to 60 then from 10 to 40 from 10 to 40. So one value is put, by the behaviour
  that started last, and what `by` gives is added to it whichever came first. One that states only its
  end sets out from the whole value at its start, the added part included; begun halfway through the
  first, from the value just then.
- At once, by 60 and to 90 go from 0 to 150, and of two with an end the later one alone shows. Neither
  sets out from the other's start: a stretch from 80 to 50 % beside one to 70 % leaves 100 to 70 %.
- Stretches: `by` multiplies the size there is (to 50 % then by 150 % ends at 75 %); one with an end
  replaces it, a `by` before it included (by 50 % then to 100 % ends at 100 %).
- Sizes and opacity go by the same rules. `ppt_w` states the size `p:animScale` stretches: stretched to
  200 %, a change of `ppt_w` to 0.1 ends at 0.2 of the slide's width.
- A motion path counts from where the shape rests, whatever moved it before: after one by 0.3 of the
  slide's width, one by 0.4 goes from 0 to 0.4. That holds for `pathEditMode` `relative` and `fixed`,
  for a second and a third click, after an entrance that moved `ppt_x` and with a turn in between.
  `ppt_x` after a path sets out from where the path left the shape, and a path replaces `ppt_x`.
- In a value, `#ppt_x` is where the shape rests and `ppt_x` where it stands as the behaviour begins:
  after a path by 0.3, `ppt_x` to `1+ppt_w/2` leaves the slide from 0.3 on, and `ppt_x` to `ppt_x+0.2`
  goes from 0.3 to 0.5, evenly. The movie shows the start one frame early while the shape moves.
- A path and a change that puts `ppt_x`, begun at the same time, leave the shape with its middle on the
  slide's upper edge. The playback leaves it at its height.

### Ranges of characters

`letters.py` aims turns, growths, moves, fades and colours at `p:charRg` ranges of a text; `pieces`
reads what a range turns about over wrapped lines and two sizes and what two effects at one time do
to letters both cover; `turns` plays ranges one after another, some of them after the whole text or its
paragraph; `built` plays them after an effect of the whole text or a paragraph that a build names.

- The range takes the character `st` and stops before `end`; the end of a paragraph counts as one.
- Every line the range touches, one a wrap makes as well, is a piece of its own. It turns and grows
  about the middle of its letters' advances, 0.2 em above the line's baseline, em being the largest size
  on the line; letters of two sizes on one line are one piece.
- A range whose `end` comes before its `st` plays on the whole text as one piece, over two lines too. Equal
  ends and a range that starts past the text do nothing; one that runs over its end stops at the last letter.
- An effect of the whole text does not play where a later effect has letters of that text: the words stand from
  the slide's start. An effect of a paragraph, or of a range that holds the later one's letters, plays on those
  letters alone and the others stand. The later effect plays on its letters. A `p:bldP` that names the
  group of the first effect changes nothing of this.
- Of two ranges that cover each other in part the later plays on its letters, and the earlier on all the rest of
  the text as one piece; a colour so covered in part paints nothing. Two effects on the same range both play. A range that holds the one of an effect
  begun with it: neither plays.
- An effect on letters that names a group a `p:bldP` of its shape lists (`grpId`) does not play, and the effect
  of the whole text or the paragraph plays on every letter. Beside one, the second of two paragraphs that
  both start at 500 ms started at 3000 ms, when that effect would have. `named` asks what the rule of this is.
- The playback plays both effects on what they name: the earlier on all its letters, the later on its own.

### Targets

`targets.py` aims effects at a shape's background (`p:spTgt` with `p:bg`), read in the show of PowerPoint
16.114, and with `shadows` and `lit` at the background and at the first paragraph of shapes with a shadow, a
reflection, a glow, soft edges or an inner shadow, read in its movie.

- The background is the shape's fill and its line. Its words stand from the slide's start while an entrance
  has not brought the background in, and stay after an exit has taken it away.
- A turn and a motion path carry the fill and the line, about the middle of the shape and by the path's own
  way; the words stay where they are, neither turned nor moved.
- A change of `fillcolor` colours the fill alone. One of `style.color` changes nothing, neither the shape
  nor its words.
- An effect on the first paragraph (`p:pRg`) beside one on the background brings in that paragraph alone; the
  second one, which no effect aims at, stands from the start.
- The shadow and the glow of a shape belong to its background: they fade in and out with it, and as one
  picture with the fill, no shadow showing through a shape half faded in. The shadow of the words of a shape
  with neither fill nor line comes with the background too, while the words stand from the start.
- An effect on a paragraph leaves the shadow and the reflection of its shape as they are: both stand whole
  from the slide's start, the parts of paragraphs that have not come yet included, and stay in place while
  a paragraph moves away.
- The glow, the soft edges and the inner shadow of a shape with a fill or a line come with its background and
  stand whole while a paragraph fades in, as the shadow does. In a shape with neither they change nothing,
  neither its words nor what a paragraph's effect shows of them.

### Words

`words.py`. A text of three words moves down word by word (`p:iterate`), 600 ms a word and 400 ms from
one word to the next, so a run lasts 1400 ms.

- `repeatCount`, `autoRev`, `spd`, `accel`, `decel`, `tmFilter`, `repeatDur` and `fill` of the effect act
  on the whole run: the second play starts at 1400, the reversal plays the last word back first, half
  the speed doubles the words' lengths and the time between them.
- `dur` on the effect changes nothing: the last word plays to its end.
- A repeat of the behaviour repeats each word on its own.
- A repeat until the next click stops where the click finds it: words that play stand where they are.
