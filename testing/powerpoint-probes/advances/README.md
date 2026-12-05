# Advances probe

Settles the width PowerPoint measures a word at when it decides where a line breaks, in Verdana and
Meiryo (the faces whose SmartArt nodes the SmartArt lines probe saw wrap one line more here), with
Arial beside them.

```bash
REFERENCE=<path to the reference binary> ./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<job>
```

`make_decks.py` writes two decks over the kerning-free masters of `kinsoku-strict.pptx` (every
`kern` its styles state removed), `run.sh` has PowerPoint draw them as PDF and `read.py` reads them
into `readings.json`. `sfnt.py` reads a face's `hmtx` and `cmap` without a font library.

| Deck | Holds | Reads |
| --- | --- | --- |
| `origins` | one unwrapped line a box of `Review Draft Build mix Wavy 0123` in Verdana, Meiryo, Arial and Tahoma at 12, 18, 28 and 33 pt | each glyph's advance, from the next glyph's origin |
| `sweep` | a word alone in boxes whose width steps 0.05 pt around the word's width: plain, hanging 22.5 pt under a bullet (`buNone`, `buChar` with and without `buFont`), and the bulleted paragraph with the run stating `kern="1200"`; Verdana `Review` at 33 and 28 pt and `Draft` and `approve`, Meiryo `approve` and `Review`, Arial `Review` | each box's line count |

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.

- A glyph's advance is its `hmtx` advance at the size on the nearest eighth of a point, in Verdana,
  Meiryo, Arial and Tahoma alike (`origins`: every pair within the PDF's grid of the snapped
  advance, a space read with the glyph before it).
- A word fits a box when its snapped advances sum to at most the box's width: Verdana `Review` at
  33 pt (117.75 pt on the grid, 117.853 pt exact) fits from 117.753 pt and breaks at 117.703 pt;
  no tolerance is added. Under a bullet hanging 22.5 pt the word starts at the hang, and the box
  has to hold the hang and the word (140.25 pt), the bullet face (`buFont` or the run's) changing
  nothing. Without a bullet the first line starts at the left edge: `marL` and a negative `indent`
  of equal size leave the whole width to the word.
- A run that states `kern="1200"` is kerned at 12 pt and above in Verdana (`kern` table only) and
  Meiryo (both tables), not in Arial's `Review`: Verdana `Review` at 33 pt fits from 139.5 pt
  with the hang, 0.75 pt under the unkerned width, and Meiryo `approve` at 23 pt 0.25 pt under.
  A SmartArt's runs state it, so a SmartArt node is measured kerned.
- Measured without the threshold, a word of these faces is wider than PowerPoint sets it, and a
  node whose longest word sits between the two widths breaks one line early.

`crates/typeslides-text/tests/advances_probe` lays every box out again and compares the line
counts (792 of 792 boxes).
