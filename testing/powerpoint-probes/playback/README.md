# Playback probe

Settles whether PowerPoint for Mac's movie export can be driven under the PowerPoint lock to give
frames of a slide show at known times, and how its timeline places transitions, auto-advance and
click steps. The playback VRT mode (`docs/design/playback.md`, 「기준 렌더와 재생 VRT」) reads
references made this way.

```bash
python3 -I make_deck.py <work-dir>/playback.pptx
./run.sh <work-dir>/playback.pptx <work-dir>/playback.mp4 [<width> <height> [<work-dir>/playback.pdf]]
python3 -I read_movie.py <work-dir>/playback.mp4 <work-dir>/playback.json [--frames]
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`,
which needs no file-access grant. `make_deck.py` writes six slides over `latin-bullets.pptx`'s
masters, each with its own flat background and solid shapes without text, and `playback.json`
naming them. `run.sh` takes `/tmp/typeoffice-powerpoint.lock` for the one deck
(`../lib/powerpoint.sh`), has PowerPoint open it and save it as a movie
(`export_movie.applescript`), waits until the movie's size holds across two reads, closes the deck
by name, and reports a PowerPoint window left on screen that was not there before the open. The
presentation is addressed by the deck's file name, so the name must be one no other open
presentation has: `export_movie.applescript` refuses a name already open, and `run.sh` reads
BLOCKED for it. An export still running after 600 s, or answered with -1712, goes on in PowerPoint:
`run.sh` waits until the movie stops growing or the deck closes (10 minutes at most) and closes the
deck before it releases the lock, so the next export never meets it. With a width and a height it first tries to set
the movie's frame size; with a PDF path it also saves the deck as a PDF, for the comparison
below. `read_movie.py` decodes the movie with ffmpeg and prints each run of frames that shows
one state: the slide named by the background pixel at (8, 8) (`mix` while a transition blends
two), the centre colours of the three shape boxes, and the white span of the middle row.

| Slide | Content | Transition into it | Timing |
| --- | --- | --- | --- |
| 1 `static-advtm-2000` | white box | none | `advTm` 2000 |
| 2 `fade-click-fadein` | white box, fade entrance (1 s) on click | fade, `p14:dur` 1000 | `advTm` 3000 |
| 3 `push-flyin-advtm-short` | white box, fly-in from the left (2 s) after the previous | push up, `p14:dur` 1000 | `advTm` 1000 |
| 4 `wipe-no-advtm-two-clicks` | `!!box` left, spin (1 s) on click, then a fade entrance (0.5 s) on a second click | wipe right, `p14:dur` 1000 | none |
| 5 `morph` | `!!box` right, black | morph by object, `p14:dur` 2000 | `advTm` 2000 |
| 6 `end` | white box | fade, `p14:dur` 1000 | `advTm` 1000 |

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6, ffmpeg 9.0.2, pdftocairo 25.12.0. Three
exports of the same deck in one PowerPoint session.

The export:

- `save <presentation> in <path> as save as movie` writes the movie. PowerPoint answers the
  command with error -2763 (no result) and writes the file after it returns; the file appears
  empty first and holds its final size within 30 s for this six-slide deck. A deck closed before
  the file holds its size has not been tried, so `run.sh` closes it after.
- The movie is an H.264 (High profile, `yuv420p`) QuickTime file at 1920 x 1080 with no audio
  stream for this deck. Its time base is 1/600 s and frames come every 19 or 20 ticks (30.3 per
  second on average); every frame has an exact presentation time.
- The frame size cannot be chosen: `save as movie settings` reads `missing value` for every
  member and refuses `movie frame width` (「설정할 수 없습니다」). No member sets the time a slide
  without `advTm` stays.
- The colours are untagged BT.709 limited range. ffmpeg's default (BT.601) turns `C00000` into
  `AE0001`; decoded with `scale=in_color_matrix=bt709:in_range=tv` it reads `BE0000`.
- The three exports decode to identical frames (`ffmpeg -f framemd5`, 648 frames); the files differ
  only in the header's creation time.
- Against PowerPoint's own PDF of the same deck rasterized by `pdftocairo -r 144` (1920 x 1080),
  steady frames of slides 1, 2 and 6 decoded as BT.709 differ by at most 5 in any channel (every
  pixel differs a little, none by more than 64). Downscaled to 1280 x 720 against
  `pdftocairo -r 96` they differ by up to 53 at shape edges, so references are compared at the
  movie's own size.

The timeline (times are frame presentation times; a change is first seen one frame after it
starts):

- Slide 1 shows from time 0. Each transition starts when its slide's time is up and takes its
  `p14:dur`; the frames that change run 2.08 to 3.00 s (fade), 6.07 to 7.06 s (push), 9.21 to
  10.13 s (wipe), 15.25 to 17.23 s (morph), 19.37 to 20.30 s (fade).
- A slide's time counts from the end of the transition into it: `advTm` when set (slide 2:
  transition end 3.04 + 3.00 = 6.04, seen 6.07; slide 5: 17.23 + 2.00 = 19.23, seen 19.34),
  otherwise 5 s (slide 4: 10.13 + 5 = 15.13, seen 15.25).
- An effect after the previous one with no click before it starts with the slide (slide 3's
  fly-in from 7.13 to 9.13 s, 2 s linear). When the slide's effects outlast its time, the next
  transition starts when they end (slide 3, `advTm` 1000: the wipe starts at 9.17 s).
- Click steps play by themselves: the slide's time less the click steps' own durations is split
  evenly over the gaps before each click and after the last. Slide 2 (3 s, one 1 s step): the
  fade starts at 4.10 s and ends at 5.10 s, the next transition at 6.07 s. Slide 4 (5 s, steps
  of 1 s and 0.5 s, three gaps of 1.17 s): the spin is seen from 11.42 s, the fade from 13.60 s,
  the morph from 15.25 s.
- Curves: an effect without `accel` or `decel` runs linearly (the fade entrance and the fly-in);
  the fade, push, wipe and morph transitions ease in and out. The morph moves the `!!box` pair
  from left to right while its fill turns from white to black, and fades the unpaired grey box out.

So frames at known times come from the movie export: a reference frame is the decoded frame at a
recorded presentation time, its slide and step read from the movie, and its time within the step
measured from the first frame that step changes.
