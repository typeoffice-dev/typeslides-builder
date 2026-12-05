# Show links probe

Settles where PowerPoint's slide show goes for a custom show link (with and without return), the last
slide viewed link and back inside a custom show, and what it shows for program, macro, file and
other-presentation links.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir>
```

`make_deck.py` writes `links.pptx` (and one deck per link, to find a link a deck cannot be opened
with): six slides, a button per link on slide 1, a last-slide-viewed button on slide 3, custom show
0 (`CS`, slides 5 and 6) and 1 (`CS2`, slide 4), and the pen and laser pointer colours.
`laser.pptx` records two laser traces on its first slide (`TRACES` in `make_deck.py`), in green
(`p14:laserClr`), and moves on after 5 s; it was exported as a movie (`../playback/run.sh`) and
shown with its timings while its window was captured about every 0.8 s by hand.
`browse-bar.pptx` and `browse-nobar.pptx` are shown browsed in a window with and without
`showScrollbar`; their windows were captured by hand (`run slide show`, `screencapture -l`).
`drive.py` runs the show under `lockf /tmp/typeoffice-powerpoint.lock`, clicks the buttons with
`../shape-editing/mouse.swift` (PowerPoint in front for the burst), reads the show's place through
`slide show view` (`slide index`, `is named show`, `slide show name`, `current show position`,
`slide state`), reads each dialog's text through accessibility, and answers a dialog with the button
that opens and runs nothing.

Both run scripts hold the lock until no prompt is left up: after the drive they cancel any dialog
(`../cancel-dialog.applescript`), and a prompt drawn inside a window that accessibility does not list
(`../hidden-modal.applescript`) is answered with Escape, posted to PowerPoint's process; one still up
after that exits 3 with the lock released only then.

The program link is not driven: on 16.114 PowerPoint was no longer running right after its prompt
was answered 「아니요」 through accessibility (Escape did not close that prompt).

`jumpback.pptx` (`./run_jumpback.sh`, `drive_jumpback.py`) holds two slide jumps on slide 1, to slides 4
and 6; each is pressed in the show, then back is pressed twice, once by the left arrow key posted to
PowerPoint and once through `go to previous slide`.

`sidcid.pptx` (`./run_sidcid.sh`, `drive_sidcid.py`) holds slide jumps that name their slide by
relationship and by the query forms PowerPoint accepts (`num=`, `sid=`, `cid=`), some
of them disagreeing with the relationship; it is saved as a copy, then each link is pressed in the
show. `sidcid-num-only.pptx` holds the jump by number alone with an empty `r:id`, the form
PowerPoint writes to the clipboard.

## Results

PowerPoint 16.114 (macOS 26.6), 2026-10-22.

| Case | What PowerPoint did |
| --- | --- |
| Custom show, `return=true` | slide 1 → 5 → 6 (the custom show) → back on slide 1 → 2 |
| Custom show, no `return` | slide 1 → 5 → 6 → the end screen (`slide state done`) → the show ends |
| Back in a custom show | from its second slide to its first; from its first it stays |
| Last slide viewed | 1, 2, 3 by clicks, the link on 3 → 2; a click → 3; the link → 2. On the first slide, nothing viewed: stays |
| Program link | a security prompt naming the program, 「예」 · 「아니요」 |
| Macro link (`.pptx`, no VBA project) | a prompt naming the macro, 「취소」 · 「매크로 실행」 |
| File link (`.txt`) | opened in TextEdit at once, no prompt |
| Other presentation (`typeslides-probe-other.pptx`, which the probe does not write) | a security prompt naming the path, 「취소」 · 「열기」: the prompt of a missing target; a presentation that is there plays unasked as a show of its own (`../linked-show`, measured 2026-11-17) |
| Laser traces (`laser.pptx`) | no dot in the movie export (10 frames a second over the 5 s of the slide) nor in the slide show's window captures from 2.2 s to 4.8 s after the show started, while the slide moved on at its 5 s: PowerPoint 16.114 for Mac does not replay recorded laser traces |
| Slide jump forward, then back (`jumpback.pptx`, `./run_jumpback.sh`, 2026-10-30) | 1 → the link to 4 → back to 3 → back to 2; 1 → the link to 6 → 5 → 4. The left arrow key and the slide show view's `go to previous slide` alike: back after a jump goes to the slide before the one jumped to in the show's order, never to the slide that held the link |
| Browsed in a window (`browse-bar.pptx`, `browse-nobar.pptx`) | the same 1600 x 900 window with no scroll bar for `showScrollbar` 1 and 0: the two window captures differ only in the title |

| Slide jump with a relationship and `?sid=&cid=` or `?num=` | lands on the relationship's slide whatever the query says (a `sid` or `num` naming another slide, a `cid` naming a custom show that does not hold it), and the show goes on in its own order, not the custom show's |
| A save of those links | writes every one as `ppaction://hlinksldjump` with its relationship: the query is dropped |
| Slide jump by `?num=` alone, empty `r:id`, in a deck | PowerPoint asks to repair the deck (the prompt was cancelled, so what the repair makes of it is not known) |

A save of `links.pptx` keeps every action as written, and writes the other presentation's target
with its slide: `typeslides-probe-other.pptx#-1,2,` beside `ppaction://hlinkpres?slideindex=2&slidetitle=`.
