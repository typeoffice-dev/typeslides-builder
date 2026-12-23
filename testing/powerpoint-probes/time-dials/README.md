# Time dials probe

Reads the clock of every node of a slide's timing tree in the movie PowerPoint for macOS exports:
how repeats, reversal, speed, acceleration, time filters, lengths, end conditions and fills act on a
behaviour, an effect, its group and its click step, what exclusive groups do, and which attributes
change nothing. `docs/design/playback.md` 「시간 노드의 시각」, 「컨테이너의 시각」 and 「끝 조건과
애니메이션 후 효과」 state the rules the playback takes from it.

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
- Delays count from the group's own start (`excl-late`), and `dur="indefinite"` on the group changes
  nothing (`excl-indefinite`). The main sequence goes on throughout.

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
  `image;fade` fades. Letter case does not count. A wipe without a direction, and an unknown filter
  alone, change nothing.
- An `animEffect` without `transition` enters. With `transition="none"` and nothing that shows the
  shape it stayed hidden throughout.
- `syncBehavior`, `display` and `nodePh` on an effect, its behaviour or its group change nothing, and
  neither does `evtFilter` in a movie.

`attributes.py <out> ends`:

- A node of any level that states no `fill` puts its values back when it ends, even over a behaviour
  that holds: a behaviour of 2000 at 2000, an effect of `dur="2500"` at 2500.
- A filter its effect ends halfway stays at the progress it had: a fade at 50.9 % of the shape's
  opacity, a wipe at half its width, a dissolve at half its cells, leaving as entering. With
  `fill="remove"` the entering shape is gone and the leaving one whole.

### Words

`words.py`. A text of three words moves down word by word (`p:iterate`), 600 ms a word and 400 ms from
one word to the next, so a run lasts 1400 ms.

- `repeatCount`, `autoRev`, `spd`, `accel`, `decel`, `tmFilter`, `repeatDur` and `fill` of the effect act
  on the whole run: the second play starts at 1400, the reversal plays the last word back first, half
  the speed doubles the words' lengths and the time between them.
- `dur` on the effect changes nothing: the last word plays to its end.
- A repeat of the behaviour repeats each word on its own.
- A repeat until the next click stops where the click finds it: words that play stand where they are.
