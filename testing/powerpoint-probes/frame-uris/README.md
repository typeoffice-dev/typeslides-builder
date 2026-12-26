# Frame URIs probe

Asks whether PowerPoint opens a slide whose graphic frame names a graphic data URI and holds
nothing under it, for each URI `typeslides-pptx` takes as read (`repair.rs`) and two no schema
names, and one whose frame holds a table under a URI that names something else.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir> [<tries>] [<case>...]
./open_one.sh <deck.pptx> <capture dir>
```

`make_decks.py` writes one deck per URI over the masters of `writer/05_charts.pptx` as commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it: one slide, one 320 x 200 pt graphic frame with
an empty `a:graphicData` (`table-as-chart`, `table-as-unknown`: a 2 x 2 table). `run.sh` opens each through `../open/run.sh`. `open_one.sh` opens one deck
under the PowerPoint lock without waiting on the open, reads PowerPoint's modal state every second
and answers a repair prompt with ../cancel-dialog.applescript, then with its 취소 button found on a
screen capture by `cancel_place.py`.

## Results

PowerPoint 16.114 for Mac, macOS 26.6, Korean interface, 2026-11-16.

| Case | URI | Open |
| --- | --- | --- |
| `chart`, `table`, `picture`, `diagram`, `lockedcanvas` | `drawingml/2006/chart`, `table`, `picture`, `diagram`, `lockedCanvas` | repair prompt |
| `chartdrawing`, `presentationdrawing`, `compatibility` | `drawingml/2006/chartDrawing`, `presentationDrawing`, `compatibility` | repair prompt |
| `chartdr3` | `drawingml/2006/3/chartdr` | the open did not answer; PowerPoint quit with its error report, and started again it showed the deck's repair prompt |
| `control-dml`, `control-urn` | `drawingml/2006/sgProbeFrame`, `urn:typeslides:probe:frame` | repair prompt (`control-dml` as `chartdr3`) |
| `table-as-chart`, `table-as-unknown` | `drawingml/2006/chart`, `urn:typeslides:probe:frame`, each over an `a:tbl` | repair prompt |

An empty frame under a URI PowerPoint reads stops at the repair prompt as one under an invented URI
does, so a prompt here answers for the frame's content, not its URI. The four URIs that hold no
content a slide frame can carry (`chartDrawing`, `3/chartdr`, `presentationDrawing`,
`compatibility`) therefore cannot be told apart from an unknown URI this way. A table under the URI of
a chart or under an unknown one stops there too: PowerPoint opens a frame only when its URI names the
content it holds.

PowerPoint 16.114, started hidden, draws these prompts inside the document window: accessibility
lists neither their text nor their buttons, Escape does not close them, and the open's AppleEvent
waits until one is answered. Open such a deck only by `open_one.sh`, one deck per lock hold.
