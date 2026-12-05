# Show events probe

Settles what PowerPoint for Mac writes when a slide show is recorded: whether a recording writes
the event list (`p14:showEvtLst`, [MS-PPTX] 2.3.1.26) and in what form it keeps the times of the
clicks. The design is `docs/design/playback.md` 「기록한 클릭 시간」.

```bash
python3 -I make_deck.py <dir>                 # show-events.pptx and boxes.json
python3 -I record.py <dir>/show-events.pptx <out-dir>
```

`make_deck.py` writes two slides over `latin-bullets.pptx`'s masters. Slide 1 holds two click
steps (0.5 s fades of a white and a yellow box), a trigger shape whose interactive sequence fades a
third box in, and a sound (an 8 s 500 Hz tone) whose icon toggles pause on a click; slide 2 holds
one click step. The deck passes `testing/ooxml-validate` before PowerPoint opens it.

`record.py` drives 「슬라이드 쇼 › 슬라이드 쇼 녹화」 under the PowerPoint lock. The recording view's
controls expose no title; they are found by their help text: 「녹음 시작」, 「녹음 일시 중지」,
「쇼 마침」, 「카메라 켜기」 / 「카메라 끄기」, 「마이크 켜기」 / 「마이크 끄기」. The run reads
`RecordSlideShowVideoDeviceActive` (PowerPoint's defaults, 0 when the camera is off) and the camera
button's help text right before 「녹음 시작」 and stops unless both say the camera is off and the
microphone is muted. Keys go through System Events, clicks through `../slideshow/click.swift`.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.2. Inputs after 「녹음 시작」 (times taken when
each osascript returned, 0.3 to 0.4 s after the input): right arrow 6.94 s, right arrow 10.38 s,
trigger click 15.73 s, sound click 20.79 s, sound click 22.57 s, right arrow to slide 2 25.02 s,
right arrow 28.45 s, 「쇼 마침」 31.99 s.

- No slide holds `p14:showEvtLst`, `p14:triggerEvt`, `p14:nullEvt` or `p14:laserTraceLst`, and no
  narration media is written (the only media part is the deck's own tone, byte for byte). The
  trigger click and the sound's play and pause are recorded nowhere.
- Each slide's time is its transition's `advTm`: `<p:transition advTm="20804"/>` and
  `<p:transition advTm="6844"/>`.
- The click times are a tag list part per slide (relationship type
  `http://schemas.openxmlformats.org/officeDocument/2006/relationships/tags`):
  `<p:tag name="TIMING" val="|3.1|3"/>` on slide 1 and `<p:tag name="TIMING" val="|3.3"/>` on
  slide 2. Each `|` is followed by one main-sequence click's time in seconds, at most one decimal:
  the first since the slide's start, each next one since the click before. Slide 1's two values add
  up to 6.1 s against 6.16 s measured between its start and its second click; slide 2's 3.3 s
  against 3.43 s.
- `p:showPr` gains `p:penClr` (red), `p14:laserClr` (FF0000) and `p14:showMediaCtrls val="1"`.
- The recording view answered no accessibility dump within 60 s while recording, so `record.py`
  reads it only before 「녹음 시작」.
