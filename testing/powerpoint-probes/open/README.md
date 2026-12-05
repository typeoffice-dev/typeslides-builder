# PowerPoint open probe

Opens a deck in PowerPoint for macOS, prints its slide count and the kind of every shape on each
slide (placeholder, picture, chart, text box, ...), and closes it without saving.

```bash
testing/powerpoint-probes/open/run.sh <deck.pptx>
```

- `exit=0: slides=N 1:[...] 2:[...]`: PowerPoint opened the deck; each slide lists the shape
  types PowerPoint gives its shapes.
- `REPAIR: <dialog text>`: PowerPoint stopped at a dialog, such as its repair prompt. The probe
  cancels the dialog, because a dialog left open makes every later open fail with `-9074`.
- `REPAIR: PowerPoint asked to repair the deck (prompt inside a document window)`: the repair
  prompt was drawn inside an empty document window, where neither its text nor its buttons
  reach accessibility. `../cancel-dialog.applescript` clears it without bringing PowerPoint to
  the front and closes the untitled window the prompt leaves behind (its header says how).
  `(the dialog could not be cancelled)` is added when the prompt is still up afterwards.
- `BLOCKED: PowerPoint is modal with no dialog listed (<reason>)`: no dialog window is listed, yet
  File > Open is disabled or the app counts a window its window list lacks
  (`../hidden-modal.applescript`). Every open fails with -9074 in that state. The probe touches
  nothing; `../cancel-dialog.applescript` clears it with Return while no presentation window is
  up.
- `BLOCKED: a dialog was already up: <text>` (or `a dialog without text ... was already up`): a
  dialog left by an earlier open, or by somebody else, was up before this deck was opened, so the
  deck was not opened and the dialog was not touched. Without this, every deck after an
  uncancelled prompt would read `REPAIR`.
- `BLOCKED: a presentation named <deck> is already open`: a deck of the same name (an earlier
  open still going, or somebody else's) is open, so this one is not opened: it would be taken for
  the deck the probe opened, and it is not the probe's to close.
- `TIMEOUT`: PowerPoint did not answer within 60 s.
- `STUCK: a window of <deck> is still open in PowerPoint` (exit 4): a presentation or window
  named after the deck was still there after the probe closed what it could.

The probe holds `/tmp/typeoffice-powerpoint.lock` for the whole run, through
`../lib/powerpoint.sh`; started by a script that already holds it (`testing/powerpoint-open`), it
does not take it again. Repair leaves a copy of the deck open under another title,
`<deck>  -  복구됨`, which can appear seconds after the prompt is gone; so on every way out (an
open, a repair, an error, a signal) the probe closes each presentation named after the deck (its
name, or its name followed by white space), without saving, and watches PowerPoint's presentations
and windows until none has named the deck for 10 s. An open still running after 60 s goes on in
PowerPoint once osascript is stopped, so before closing, the probe waits until PowerPoint answers
again or the deck's presentation is gone (10 minutes at most).

Both tools that drive PowerPoint cancel a dialog through `../cancel-dialog.applescript`.

The open blocks while a dialog is up, so the probe looks for one every two seconds while it waits
and takes a dialog seen on two looks in a row as the open's answer. The deck is found among the
open presentations by its name, never taken as the active presentation, so a presentation someone
else has open in front is neither read nor closed.

PowerPoint repairs some defects without asking: a slide with an element it does not know opened
with no prompt on two of three tries. So a clean open shows that PowerPoint reads the deck, and
schema validity is the Open XML SDK validator's to judge (`testing/ooxml-validate`).

The probe saves nothing, so it needs no file access beyond reading the deck. Decks to check
can be copied into `work/`, which is not committed. PowerPoint is sandboxed, so a deck outside
its container may make it ask for file access; `testing/powerpoint-open` copies each deck into
the container first.
