# Colour readings probe

Settles three colours PowerPoint for macOS draws: `satMod` and `tint` written in either
order, the text of a run no stage of whose chain states a fill, and `a:sysClr` without
`lastClr`.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`run.sh` takes the PowerPoint lock itself and closes each deck on every way out
(`../lib/powerpoint.sh`).

`make_decks.py` (python-pptx and lxml) writes three decks:

| Deck | Content |
| --- | --- |
| `transforms` | rectangles filled `9BBB59` with `satMod 300000` then `tint 50000`, the two the other way round, each alone, and neither |
| `default-text` | a text box on each of two slides; the run, paragraph, list styles, master text styles and presentation default text style state no fill, the text box has no `p:style`, and the theme's object defaults are empty. The theme's `dk1` is `336699` and `dk2` is `993366`; slide 2 maps `tx1` to `dk2` with `p:clrMapOvr` |
| `system-colors` | on a `808080` background, rectangles filled `<a:sysClr val="windowText"/>` and `<a:sysClr val="window"/>`, and the two with `lastClr` `FF0000` and `00FF00` |

`make_decks.py` refuses a `default-text` deck in which any of those stages holds a fill
element. `save_outputs.applescript` opens each deck, finds it by name, saves it as PDF and
as a PPTX copy, and closes it. `read_outputs.py` inflates each PDF page, matches every
filled path to the shape whose box it fills and every text operator to the page's text
box, and writes `readings.json`: the colour drawn (PowerPoint writes each channel as the
byte over 255) and, for a rectangle, the fill its saved copy holds. A repair dialog keeps
the save from returning, so a deck saved within 120 s opened without repair.

Results, PowerPoint 16.113.4 (16.113.26100421) for Mac, macOS appearance Dark; the three
sessions took 7 s with PowerPoint in the foreground:

```
deck           shape                      drawn
transforms     satMod-then-tint           E1FFBC
transforms     tint-then-satMod           DAFDA7
transforms     plain                      9BBB59
transforms     tint-only                  D5E0C4
transforms     satMod-only                BDFF00
default-text   master-clrMap              000000
default-text   clrMapOvr-tx1-dk2          000000
system-colors  windowText                 000000
system-colors  window                     FFFFFF
system-colors  windowText-lastClr-FF0000  FF0000
system-colors  window-lastClr-00FF00      00FF00
```

- `9BBB59` with `satMod 300%` then `tint 50%` draws `E1FFBC`, and with `tint` first draws
  `DAFDA7`: `typecore-color` gives both bytes.
- Text whose chain states no fill is drawn `000000` on both slides, while `tx1` is `336699`
  through the master's colour map and `993366` through the slide's override: the default
  is black, not `tx1`.
- Every deck opened without repair. `sysClr` without `lastClr` draws `000000` for
  `windowText` and `FFFFFF` for `window` with the system in Dark appearance, so it is not
  the live system colour, and the saved copy writes those as `lastClr`
  (`<a:sysClr val="windowText" lastClr="000000"/>`). A `lastClr` that is present is drawn
  as written (`FF0000`, `00FF00`). The other `ST_SystemColorVal` values are outside this
  probe.
