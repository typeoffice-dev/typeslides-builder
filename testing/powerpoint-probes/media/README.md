# Media probe

Settles how PowerPoint's slide show plays an animated GIF (how long a frame with no delay or a very
short delay shows, how often a GIF with or without a loop count plays) and what a shape whose
hyperlink highlights its click (`highlightClick`) looks like while it is held.

```bash
python3 -I make_decks.py <work-dir>
../playback/run.sh <work-dir>/gif.pptx <work-dir>/gif.mp4
python3 -I read_gif_movie.py <work-dir>/gif.mp4 <work-dir>/media.json
python3 -I drive_highlight.py <work-dir>/highlight.pptx <work-dir>/media.json <out-dir>
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
`make_decks.py` writes `gif.pptx` (five GIFs of a red and a green frame looping without end, with
delays of 0, 1, 2, 5 and 10 hundredths, and two GIFs of 20 hundredths a frame, one with a
NETSCAPE2.0 loop count of 1 and one without the extension; the slide advances after 4 s),
`highlight.pptx` (a blue shape running `ppaction://noaction`: a box with `highlightClick="1"`, the
box without it, an ellipse with it) and `highlight-plan.json`, a plan of the same presses for
`../slideshow/drive.py`. `drive_highlight.py` shows each slide alone, holds the button down on the
shape and keeps a picture at rest, while held and after, through `screencapture` (the slide-show
driver's ScreenCaptureKit grab can bring up the system's screen-recording prompt).

`read_gif_movie.py` samples the middle of each GIF in every movie frame. The movie holds about 30
frames a second, so a delay under two frames aliases; the reader names each GIF's delay as the one
(10 to 200 ms, at its best phase) whose alternation, sampled at the frames' own timestamps, matches
the most frames.

## Results

PowerPoint 16.114 (macOS 26.6), 2026-10-31, movie export at 1920 x 1080, 30.3 frames a second.

| GIF frame delay | Delay that matches every frame |
| --- | --- |
| 0 | 100 ms |
| 1 hundredth | 10 ms |
| 2 hundredths | 20 ms |
| 5 hundredths | 50 ms |
| 10 hundredths | 100 ms |

A frame with no delay shows for 100 ms; every stated delay is kept, 10 ms too.

| Loop count | Colour changes in the 4 s slide | Last change | Rests on |
| --- | --- | --- | --- |
| NETSCAPE2.0 value 1 | 3 (two plays) | 627 ms | the last frame |
| no extension | 1 (one play) | 232 ms | the last frame |

A GIF plays its loop count plus the first play and rests on its last frame; without the extension
it plays once.

The click highlight (2026-10-31, a 2048 by 1152 point display at 2 pixels a point): while the
button is held on a shape whose link has `highlightClick`, the show draws a dashed line on the
shape's bounding box, the ellipse's too: 1 point wide centred on the edge, dashes 4 points long,
`#CC01CC` and `#32FF33` (in sRGB) in turn, each edge starting at its left or top end with the
first colour. Nothing is drawn after the button is let up, and nothing on the shape without the
flag.
