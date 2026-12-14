# Recorded trigger click probe

Reads whether PowerPoint for macOS replays a click on a trigger shape that a slide's recorded event
list holds (`p14:showEvtLst`, `p14:triggerEvt type="onClick"` with the shape's `objId`, [MS-PPTX]
2.3.3.31). PowerPoint for Mac's own recording writes no event list; other writers do.

```bash
python3 -I make_deck.py <work-dir>/rec.pptx
../playback/run.sh <work-dir>/rec.pptx <work-dir>/rec.mp4
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
The deck passes `testing/ooxml-validate`.

## Results

PowerPoint 16.114 (build 16.114.26101123): the movie shows the black box of the button's trigger
sequence from 1.0 s, the time the record clicks the button, and the slide stays to its `advTm`
(4 s): the recorded click on the shape plays its trigger sequence at its time.

## Media events

`media.py` writes a deck whose first slide holds a sound object (a 660 Hz tone of 6 s) with no
effect that plays it, and records it played at 1000 ms, paused at 2000 ms, resumed at 2500 ms and
stopped at 3500 ms (`p14:playEvt`, `p14:pauseEvt`, `p14:resumeEvt`, `p14:stopEvt`).

```bash
python3 -I media.py <work-dir>/media.pptx
../playback/run.sh <work-dir>/media.pptx <work-dir>/media.mp4
```

PowerPoint 16.114: the tone sounds from 1.0 s to 2.1 s and from 2.6 s, and the movie's sound ends
at 3.5 s, read per 100 ms window: each record plays at its time.
