# Transition times probe

Reads when a transition of an exported movie starts and ends, from outside the transition, and which part
of its length the frame shows it for. `testing/reference` places a transition's frames by the second.

```bash
python3 -I make_deck.py <work-dir>/times-spans.pptx spans
../playback/run.sh <work-dir>/times-spans.pptx <work-dir>/times-spans.mp4
python3 -I read.py <work-dir>/times-spans.mp4 <work-dir>/times-spans.json --spans ../../reference/transition-spans.json
```

The same with `options` for `spans` adds the other options of the PowerPoint 2010 transitions to the file.

`<work-dir>` is a folder PowerPoint opens files of (`../playback/README.md`). `make_deck.py` writes slides
of two dials of `../time-dials`, one turned by the slide's first step and one by a recorded click, with a
transition between each two: the dials of the slide before stop where it starts, those of the slide after
start where it ends. `spans` holds each transition of the playback VRT's decks once, 2 s long, and
`options` those of the deck of the options (`playback-p14-options`); `lengths` fades, wipes and pushes of
500 to 1700 ms between slides of 700 to 1300 ms, whose times are no whole number of frames. `read.py`
prints each transition's start and end by the dials, and the shares of its stated length at which the
frame first leaves the slide before and last differs from the slide after, seen as the reference tool sees
a frame (thumbnails of 8 by 8 pixel means, past 4 levels).

## Results

PowerPoint 16.114 for Mac, macOS 26.6.

- The dials stand still for about 110 ms longer than the stated length, whatever that is (500 to
  2000 ms), and the transition plays in the middle of that time.
- Most transitions are seen from the start later than they stop being seen before the end, or the other
  way round. The far ends are `zoom` (0.015 to 0.51 inwards, 0.494 to 1 outwards), the corner `pull`
  (0.001 to 0.48), `comb` of columns (0.18 to 0.642) and `drape` (0.311 to 1). A fade is seen from 0.196 to
  0.805, a wipe from 0.107 to 0.912.
- A share does not depend on the length: over 13 fades, 7 wipes and 7 pushes of 500 to 2000 ms the middle
  of what is seen stands within 30 ms, a frame, of where the shares put it.
- The movie does not depend on whether PowerPoint is in front or hidden while it exports, nor on the
  machine's load: two exports of `lengths`, one each way, hold the same video stream byte for byte.
