# Effect sound probe

Reads how PowerPoint for macOS writes and plays the sound of an animation effect (「효과 옵션 ›
소리」) and 「이전 소리 중지」, which the playback reads as `MediaCall::Sound` and
`MediaCall::StopSounds` (`docs/design/playback.md` 「소리」).

```bash
python3 -I ../animation-xml/make_base.py <work-dir>/base.pptx 3
# a short WAV file in <work-dir>, e.g. tone.wav (880 Hz, 0.5 s)
./run.sh <work-dir>/base.pptx <work-dir>/sounds.pptx <work-dir>/tone.wav
python3 -I ../animation-xml/extract.py <work-dir>/sounds.pptx
../playback/run.sh <work-dir>/sounds.pptx <work-dir>/sounds.mp4
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
`run.sh` holds the PowerPoint lock while `add_sounds.applescript` adds a fade to slides 1 and 2
(on click, and after the previous effect), gives each the sound through `import sound file`,
adds an effect with `sound effect stop previous` on slide 3, and saves the deck.

## Results

PowerPoint 16.114 (build 16.114.26101123).

- The sound is a `p:audio` in the effect node's `p:subTnLst`: its `p:cMediaNode` holds a `p:cTn`
  with `display="0" masterRel="sameClick"`, the start condition `evt="begin"` naming the effect
  node (`p:tn val`), the end condition `evt="onStopAudio"` on `p:sldTgt`, and the target
  `p:sndTgt r:embed` (an audio relationship of the slide to the WAV part) with the file's name.
- 「이전 소리 중지」 is a `p:cmd type="evt" cmd="onstopaudio"` on `p:sldTgt` in the effect's
  `p:subTnLst`, started by `evt="begin"` of the effect node.
- The movie export sounds the tone when the effect starts (2.30 s on the click slide, 5.05 s on
  the slide whose effect starts with it), 0.5 s before the shape the effect brings in appears
  (its visibility set is at 499 ms), for the file's length once.
- The `import sound file` on the third slide's first effect was replaced by the stop setting of
  the effect added after it: the saved slide holds one effect with the stop command.

## Stopping

`make_deck.py` writes `stops.pptx` (README of the deck in its docstring): two effect sounds that
overlap, 「이전 소리 중지」 after them, a transition sound with a stop, and a long sound across
a slide change. Read the movie (`../playback/run.sh`) per 100 ms window by tone and background.

PowerPoint 16.114: the 440 Hz sound at 0 s and the 660 Hz sound at 1 s sound together, and the
stop at 2 s ends both. A step with an effect sound lasts until the sound's file has played out:
the first slide (`advTm="3000"`) moved on at 5 s, when the 4 s sound started at 1 s ended; in the
click deck the next click came 4 s after the one whose 4 s sound it started; the 8 s sound held its
slide 8 s past `advTm="2000"`. The movie export plays no transition sound, so whether a stop ends
a transition or hyperlink sound is not read from it.

## The same sound twice

`same.py` writes one slide whose sound `ab.wav` (1 s of 440 Hz, then 3 s of 880 Hz) starts with
box A at 0 s and again with box B at 1 s.

PowerPoint 16.114: 440 Hz alone from 0 s, 440 Hz and 880 Hz together from 1.0 s, 880 Hz alone from
2.2 s: the second start plays a copy of its own beside the first.
