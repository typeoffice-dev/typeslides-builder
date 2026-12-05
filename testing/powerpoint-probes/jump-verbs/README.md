# Show jump verbs probe

Settles the numbers PowerPoint gives the six show moves (`ppaction://hlinkshowjump?jump=<verb>`)
in the binary PowerPoint 97-2003 format.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir>
typeslides import <work-dir>/verbs.ppt <folder> --literal
```

`make_deck.py` writes `verbs.pptx`, one slide of six buttons named after the verb each jumps by, in
an order unlike the format's. `run.sh` has PowerPoint save it as `verbs.ppt` under the PowerPoint
lock. Importing the copy reads each button's `InteractiveInfoAtom` `jump` field by the numbers of
[MS-PPT]: 1 next, 2 previous, 3 first, 4 last, 5 last viewed, 6 end.

## Results

PowerPoint 16.114 for Mac, macOS 26.6, 2026-11-16: every button of the saved copy reads as the
verb it is named after, so PowerPoint writes the six verbs with those numbers.
