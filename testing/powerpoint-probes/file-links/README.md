# File links probe

Settles which kinds of file a file link (`ppaction://hlinkfile`) opens in PowerPoint's slide show
without asking.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir> [<kind>...]
```

`make_deck.py` writes `files.pptx`, one slide over `latin-bullets.pptx`'s masters with a button per
kind of `KINDS`, each a file link to `typeslides-probe.<kind>` beside the deck, and those files: a 4 x 4
picture of each picture kind, a one-page PDF, a one-slide deck, a short text otherwise. `run.sh`
starts the show under the PowerPoint lock and `press.py` presses each button (PowerPoint in front for
the presses): it reads the dialogs PowerPoint shows, answers one with the button that opens and runs
nothing (취소), answers a dialog of the system's launch agent with 취소, and closes by its close
button any window another application opened for the probe's file. The lock is released only once
PowerPoint shows no dialog, modal state or window on screen.

Scripting another application (a browser) from the probe would make macOS ask the person for
permission; the probe only reads and closes windows through accessibility.

## Results

PowerPoint 16.114 for Mac, macOS 26.6, 2026-11-16.

| Kind | Pressed in the show |
| --- | --- |
| `txt`, `bmp`, `gif`, `jpg`, `jpeg` | opened at once, no prompt (the pictures in Preview) |
| `htm`, `html` | opened at once in the default browser |
| `wri` | handed on at once: the system opened it with the application it pairs with the kind (here LibreOffice, whose first-launch check the probe cancelled) |
| `pptx` | opened at once as a slide show of its own |
| `png`, `pdf`, `rtf` | a prompt naming the file (「… 여는 중」), answered 취소 |
