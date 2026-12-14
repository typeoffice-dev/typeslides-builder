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
