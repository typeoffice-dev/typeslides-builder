# Numbered slide jumps probe

Settles which slide PowerPoint takes for a slide jump that names its slide by number, slide id and
creation id with no relationship (`ppaction://hlinksldjump?num=<n>&sid=<id>&cid=<id>`, empty
`r:id`), the form PowerPoint writes for a slide jump it copies out of a deck.

```bash
python3 -I make.py <job>
python3 -I probe.py <job> <out> [<clip.zip>]
```

`make.py` writes `target.pptx`, six slides whose `p:sldId@id` is 256 to 261 and whose
`p14:creationId` is 1001, 2002, 3003, 2002, 5005 and 6006 (slides 2 and 4 share one), with custom
show 0 holding slides 5 and 6 and custom show 1 slide 4, and `clip.zip`, the GVML clipboard package
of `../clipboard/clips/drawing/hyperlinks.zip` with one paragraph per case, each a run whose
`a:hlinkClick` holds the case's jump. `probe.py` saves the person's clipboard, writes the clip (or
`<clip.zip>`) as the GVML type, has PowerPoint paste it on the deck's first slide and save a copy
under the PowerPoint lock, restores the clipboard, and writes `readings.json`: per case the action
and the slide its relationship names.

## Results

PowerPoint 16.114 for Mac, macOS 26.6, 2026-11-16.

| Case | Jump | Slide |
| --- | --- | --- |
| `num` | `num=3` | 3 |
| `num-sid` | `num=3&sid=261` | 6 |
| `num-cid` | `num=3&cid=6006` | 3 |
| `cid-wins-over-sid` | `num=3&sid=260&cid=6006` | 6 |
| `both-match-later` | `num=3&sid=259&cid=2002` | 4 |
| `first-cid` | `num=3&sid=260&cid=2002` | 2 |
| `nothing-num` | `num=3&sid=399&cid=9999` | 3 |
| `nothing-at-all` | `num=9&sid=399` | `ppaction://noaction` |
| `sid-custom-show-1`, `sid-custom-show-0` | `num=3&sid=260&cid=1`, `cid=0` | 5 |
| `sid-only`, `cid-only` | `sid=258`, `cid=5005` | nothing pasted: a clip holding either pastes no shape |

Walking the slides in order, a slide matching both `sid` and `cid` wins; otherwise the first slide
whose creation id is `cid`, then the slide whose id is `sid`, then the slide at position `num`;
without `sid` the slide at `num`. `cid` is the slide's creation id: one equal to a custom show's id
changes nothing.

## Links that name what the package does not hold

Settles in which parts PowerPoint asks to repair a presentation for a slide jump without its
relationship and for a link to a custom show it does not have.

```bash
python3 -I make_parts.py <out-dir>
```

`make_parts.py` writes a deck of the corpus for each kind of part: `jump-<part>` holds a slide jump
with an empty `r:id`, `show-<part>` a link to custom show 7 of a presentation without custom shows.
`jump-hover` holds the jump as a shape's `a:hlinkHover`, and `actions-empty` and `actions-none` the
other actions with an empty `r:id` and without one, on a shape and on words. Each deck was opened,
the repair was taken where PowerPoint asked, and the presentation was saved.

PowerPoint 16.114 for Mac, macOS 26.6, 2026-12-30:

| Part | Slide jump | Link to a custom show |
| --- | --- | --- |
| slide, slide layout, slide master, notes master | asks; saved as `<a:hlinkClick r:id=""/>` | asks; saved the same way |
| handout master | asks (cancelled) | asks (cancelled) |
| SmartArt, in its data and its drawing | asks; saved as `<a:hlinkClick r:id=""/>` in both | asks; saved the same way |
| notes page | opened; saved as a jump to the page's own slide | asks; saved as `<a:hlinkClick r:id=""/>` |
| modern comment, chart title, title of an extended chart | opened; saved unchanged | opened; saved unchanged |
| shape over a chart | opened; the drawing is not in the saved file | the same |

`jump-hover` asks. The actions `hlinkfile`, `hlinkpres`, `program`, `ole`, `macro`, `media` and
`noaction` are opened with an empty `r:id` and without one, and saved with an empty one.
