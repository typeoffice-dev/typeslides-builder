# Narration write probe

Settles whether PowerPoint for Mac takes a narration written by `typeslides_doc::narration_edit`
in its own recording's form (`docs/design/playback.md` 「PowerPoint 녹음의 저장 형태」, 「쓰기」): that
it opens the deck without repair, keeps the form when it saves, and plays the slides at the
recorded times in its movie export.

```bash
./run.sh <job-dir>
python3 -I ../playback/read_movie.py <job-dir>/movies/narrated.mp4 <job-dir>/deck.json
python3 -I ../narration/read_audio.py <job-dir>/movies/narrated.mp4 <job-dir>/deck.json
```

`<job-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
`make_deck.py` writes two slides over `latin-bullets.pptx`'s masters, each with its own flat
background: the first with two click steps (0.5 s fades of a white box on the left and one in the
middle), the second with one, and a 6 s 700 Hz tone. `run.sh` records the tone as AAC mono 48 kHz
(`afconvert`), narrates slide 1 over 5000 ms with clicks at 1500 and 3100 ms and slide 2 over
4000 ms with a click at 1200 ms (the `narrate` example of `typeslides-doc`), then under the
PowerPoint lock has PowerPoint open the deck, save a copy and save it as a movie
(`../narration/deck.applescript`). A dialog or a repaired copy stops the run.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.2. Windows PowerPoint is not available on
this machine and was not tried.

- PowerPoint opened `narrated.pptx` with no dialog and no repaired copy, and read `show with
  narration` as true (the deck has no `p:showPr`).
- The saved copy keeps each slide's `p:audio isNarration="1"`, the step-0 `playFrom(0.0)` effect,
  `advTm` with `p14:dur="2000"` and the `TIMING` tags (`|1.5|1.6`, `|1.2`). PowerPoint stored the
  two identical recordings and icons once.
- The movie (9.04 s, a frame every 33 ms) first draws the left box's fade at 1.55 s and the middle
  box's at 3.14 s, shows slide 2 from 5.02 s, first draws its fade at 6.27 s (1.25 s into the
  slide) and ends at 9.04 s: each recorded time, within two frames. The tone sounds from 0.0 to
  9.0 s. Neither narration's picture is drawn.
- TypeSlides's show plan starts the same click steps at 1500 and 3100 ms and moves on at
  5000 ms (`typeslides-doc` test `a_narrated_slide_plays_its_recorded_clicks_and_moves_on_at_its_recorded_time`),
  and its show does not draw the pictures (`typeslides-playback`
  `a_narration_picture_is_not_drawn_in_the_show`).
