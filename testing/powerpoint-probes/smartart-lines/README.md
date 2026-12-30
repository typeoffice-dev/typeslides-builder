# SmartArt lines probe

Settles how PowerPoint sets the lines of a SmartArt's node text, which stand lower than the same
text body in a text box (`../smartart-text`). Each SmartArt is laid out and saved by PowerPoint
first; the bodies it saved in its drawing part are then set in plain text boxes at their nodes'
`txXfrm`, as saved and with `compatLnSpc="1"`, and all three are drawn by PowerPoint and read back
line by line.

```bash
TYPESLIDES_CLI=<path to typeslides> REFERENCE=<path to the reference binary> TYPECORE_FONTS=<app font set> \
  ./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<job> [mixed|fit|sweep]
```

`deck.tsx` is one SmartArt a slide on the feature deck's master: process SmartArts of two, three
and five items, with one, two, four and seven sub-items, sub-items long enough to wrap, three items
each with sub-items, and frames 1800000 to 5400000 EMU high (which set the size the layout picks);
two list SmartArts; and six process SmartArts whose paragraphs `faces.py` gives 80, 100 and 150 %
line spacing and 0 and 50 % space after in the data model, which PowerPoint keeps over its layout's
spacing (it keeps its own sizes over the run sizes stated there). `faces.py` writes the deck once a
face, the theme's minor Latin font set to it; `run.sh` has PowerPoint save a copy of each
(`../diagram-cache/save_copy.applescript`, under the lock), `copies.py` writes each copy's text
boxes (two slides a SmartArt) and `nodes.json`, `testing/reference render` has PowerPoint draw the
saved decks and the copies as PDF, and `read.py` writes `readings.json`: each node's face, box and
body (insets, anchor, every paragraph's level, indents, spacing, bullet and runs) with its baselines
below its `txXfrm` top as the SmartArt (`smartart`), the text box (`box`) and the text box with
`compatLnSpc` (`compat`), on the PDF's grid of 0.24 pt.

| Varied | Values |
| --- | --- |
| face | Calibri, Arial, Aptos, Candara, Times New Roman, Verdana, Tahoma; Yu Gothic, Malgun Gothic, Meiryo, MS Gothic, Batang, Gulim, Microsoft YaHei |
| layout | process (12 slides), list (2) |
| items, sub-items | 2, 3, 5 items; 0 to 7 sub-items; sub-items of one to four lines |
| line spacing, space after | the layout's 90 % and 35 / 15 %; 80, 100, 150 % with 0 %; 100 % with 50 % |
| anchor | top (nodes with sub-items), middle (nodes without) |

With `mixed`, `run.sh` exports `mixed.tsx` instead: seven process SmartArts whose node lines hold
Latin words, East Asian words, both on one line (Latin first and East Asian first), lines of one
script each alternating within a node, and one East Asian word on a first line that wraps before
it. `pairs.py` writes the deck once a face pair, the theme's minor Latin and East Asian fonts set to
the pair and the placeholders `K1` to `K5` set to words of the pair's script, and `read.py` writes
`mixed-readings.json`, each node carrying its East Asian face as `ea`.

| Varied | Values |
| --- | --- |
| face pair | Calibri and Malgun Gothic (Korean), Arial and Meiryo (Japanese), Candara and Yu Gothic (Japanese), Times New Roman and Microsoft YaHei (Simplified Chinese); Bauhaus 93 and MingLiU, Gabriola and MingLiU (Traditional Chinese), Bauhaus 93 and Batang (Korean), whose Latin face reaches further above the baseline and East Asian face further below |
| lines | Latin, East Asian, both in either order, alternating, wrapped from Latin to East Asian |

With `fit`, `run.sh` exports `fit.tsx`: process SmartArts of one parent with four to eight sub-items
in frames 4700000 to 6400000 EMU tall and 6000000 to 10000000 EMU wide, with three items and with
two, and parents whose first line holds a Latin word and an East Asian word with a space between,
without one, and with a short Latin word. `pairs.py fit` writes it for Arial and Meiryo, Calibri
and Meiryo, Arial and Yu Gothic, Arial and Malgun Gothic, and `read.py` writes `fit-readings.json`.

With `sweep`, `run.sh` exports `sweep.tsx`: the fit deck's `one` in frames whose node text
rectangles run from 241 to 289 pt tall in steps of 2 pt, and a parent of one sub-item in frames
whose text rectangles run from 180 to 230 pt in steps of 2.5 pt. `pairs.py sweep` writes it for
Arial with Meiryo and with Yu Gothic, and for Yu Gothic, Meiryo, Microsoft YaHei and Calibri set
as both fonts; `read.py` writes `sweep-readings.json`. `wrapbox.py` writes text boxes as wide as
`one`'s node holding 「Build 構築」 at 38 to 46 pt in Arial with Meiryo, Yu Gothic and Malgun
Gothic, to read where each size breaks the line.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6; 14 decks of 18 slides, 916 s.

- A SmartArt's node text sets every line by its face's own line, where a text box sets it at 1.2
  of the size: the larger of the face's single-line extent (`usWinAscent + usWinDescent`, or the
  typographic ascender and descender under `USE_TYPO_METRICS`) and its `hhea` ascender, descender
  and line gap, with the single-line descent below the baseline. In a face whose code pages name
  a Japanese, Chinese or Korean one the line is 1.3 times the single-line extent, what it adds
  split evenly above and below. Line spacing and paragraph spacing percents are taken of that line.
  Every other rule (the part of a line below its baseline at any spacing, the first baseline,
  whole-point baselines, a block held at the middle ending at the last line's descent) is the text
  box's, read with that line. This is the line PowerPoint sets chart titles by
  (TypeCORE's `testing/powerpoint-probes/chart-plot-area`).
- A line is set by the faces of its own words and its run's Latin face, joined: as far above the
  baseline as the tallest of their lines reaches and as far below as the deepest. A line of Latin
  words alone takes the Latin face's line, whatever face the paragraph's other lines take; a line
  of East Asian words alone stands taller than the East Asian face's line where the Latin face
  reaches further above (Bauhaus 93 and Gabriola against MingLiU and Batang). A first line of Latin
  words wrapped before an East Asian word stands where the Latin face puts it, and alternating
  lines step by alternating lines. A paragraph's space after is taken of its last line:
  「下書き Draft」 in Candara and Yu Gothic, wrapped before 「Draft」, stood the next paragraph 2 pt
  higher than its East Asian line would. 290 of the 292 baselines of the seven pairs stand within
  half the grid of that rule and two a whole point higher; the taller line alone, without the
  join, misses 81 (PowerPoint 16.114, build 16.114.26101123; 7 decks of 7 slides).
- PowerPoint fits the text no taller than the text rectangle of a node at its constraint size,
  the frame's width wide and 0.6 of it tall, before the row is scaled to the frame: a parent of
  seven sub-items keeps 40 pt in Arial and 38 pt in Calibri in frames 4700000, 5400000 and 6100000
  EMU tall, and the size follows the frame's width (`fit-readings.json`, 4 decks of 16 slides).
  A word with no space between Latin and East Asian letters is fitted by its parts: 「Build構築」
  takes 45 pt in Arial and Yu Gothic, where the whole word would need 34.
- The fitted block ends where its last line's descent does, as a block held at the middle ends:
  below a line spaced at 90 % that is 0.025 of the line past its box. A parent of one sub-item in
  Yu Gothic, Meiryo and Microsoft YaHei keeps a point less wherever the lines leave less room than
  that (`sweep-readings.json`, 6 decks of 46 slides); the search runs from the largest size down.
- Arial with Meiryo keeps 37 to 39 pt on `one` in every frame from 279 pt up, where its lines at
  41 to 44 pt fit with up to 20 pt free; text boxes of the node's width break 「Build 構築」 after
  「Build」 from 41 pt up in Meiryo, Yu Gothic and Malgun Gothic alike (`wrapbox.py`), and Arial
  with Yu Gothic keeps the sizes the rule fits on the same slides.
- Arial's line is its `hhea` line, 1.1499 of the size, against its Windows extent 1.1172: its
  node text stands higher than in a text box. Candara's descent is its Windows one (550), not its
  `hhea` one (564). Yu Gothic's line is 1.3 times its Windows extent (1.6732), not its `hhea` line
  with the gap (1.6021).
- The rule places 1650 of the 1652 SmartArt baselines within half the grid, every middle-held
  node among them. Two stand a whole point higher than it puts them (Candara `kids4` line 5,
  Verdana `list6` line 4), each the last of several sub-item lines: a size PowerPoint lays out
  finer than the whole point its drawing part saves steps them so, and no size finer than the
  saved one is in the deck. Which lines it steps so varies from one layout of the same SmartArt
  to the next.
- `compatLnSpc="1"` changes nothing: all 1652 baselines of the boxes holding it stand where the
  boxes without it stand.
- The text boxes follow the text box's rules (`../anchored-spacing`, `../text-metrics`) at all
  but one baseline: Candara `faft` line 2 stands a whole point higher.
- The item count, the sub-item count, the frame and the layout change only the sizes and the
  boxes: the rule reads none of them.
- Every run of a saved node states `kern="1200"`, so the text is kerned in the faces that kern
  (Verdana through its `kern` table, Meiryo through both tables); `readings.json` records the
  threshold a run states and the test sets it. Unkerned, a node wraps into one line more in
  Verdana and in Meiryo's `wrapped` node (`../advances`).
- The letters of a node's text advance by their faces' own widths, not by the eighths of a point a
  text box takes: 197 of 198 lines of SmartArt text in Arial, Century Schoolbook and Times New Roman
  at 8 to 43 pt (`zenodo/3942767`, `zenodo/8181282`) are as long as the sum of their faces' advances
  within 0.05 pt, and up to 0.49 pt off the sum on eighths; one line is kerned. The text boxes of
  those pages follow the eighths.
- A shape PowerPoint turned holds in `dsp:txXfrm` the turn of its text past its own: 90 degrees
  with 270, 180 with 180 and 270 with 90 (`zenodo/8181282`), so each text stands upright in the PDF.

`crates/typeslides-text/tests/smartart_lines_probe` lays every node out again by the rule
(`BodyProperties::face_lines`) against the SmartArt's baselines and as a text box against the
box's, each within half the grid, the mixed and fit pairs included. `crates/typeslides-doc/tests/smartart_fit_probe`
authors every SmartArt of the four decks again and compares the sizes the layout fits with the
sizes PowerPoint saved: 520 of the 532 slides fit as PowerPoint fitted them. The 12 others are
listed there: nine of Arial and Meiryo, Bauhaus 93 and MingLiU's `ea` 0.002 px over the room and
Microsoft YaHei's `one267` 0.017 px under it, and Candara's `parents`.
