# Anchored spacing probe

Settles where PowerPoint puts the lines of a body held at the middle or the foot when its lines are
spaced off single or its paragraphs have space after: the rule the node text of a SmartArt sits by
(`testing/feature-deck/vrt-findings.md`, F3, `drawing/diagram-cache`). Text boxes laid out like the
nodes of a process SmartArt are drawn by PowerPoint, saved as PDF and read back line by line.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes `spacing.pptx` over `kinsoku-strict.pptx`'s masters (as the commit it names
holds it) and `boxes.json`; `run.sh` has PowerPoint draw it through `testing/reference render`, and
`read.py` (pdftocairo) writes `readings.json`: every line's baseline below its box's top, in points,
on the PDF's grid of 0.24 pt.

| Varied | Values |
| --- | --- |
| box | 2321718 by 2743200 EMU (a node of `drawing/diagram-cache`), 186690 EMU insets, `noAutofit`, one row of three a slide |
| paragraphs | `one`: 「Plan」 at 49 pt; `nested`: 「Build」 at 49 pt, then 「Draft」 and 「Review」 at 38 pt, level 1 with a bullet, 15 % space after; `three`: three 20 pt paragraphs. Calibri throughout |
| `anchor` | `t`, `ctr`, `b` |
| `lnSpc` | absent, 80, 90, 100, 120, 150 % |
| `spcAft` and `spcFirstLastPara` | 0 % and 35 %, each with `spcFirstLastPara="0"` and `"1"` |

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6; 216 boxes on 72 slides, 36 s in PowerPoint.

- A body held at the middle or the foot sets its first line as the same box a body held at the top
  does: its first baseline lies the line's pitch less the part below the baseline under the block's
  top (`below_baseline_pt`), at every spacing from 80 to 150 %. Holding back half of what the
  spacing adds would put 「Plan」 at 90 % 2.9 pt low.
- Without `spcFirstLastPara` the block those anchors centre or stand on the foot ends at the last
  line's single descent below its last baseline, not at the foot of the last line's box: at 49 pt
  and 80 %, the box ends 11.76 pt below the baseline and the block 12.98 pt; at 150 %, the box
  22.05 pt and the block still 12.98 pt. At 90 to 100 % in Calibri the two are the same. The last
  paragraph's space after does not count.
- With `spcFirstLastPara="1"` the block ends at the foot of the last line's box, with the first
  paragraph's space before and the last's space after counted: 「Plan」 at 150 % and no space after
  stands 9.07 pt higher at the foot than without it, and a 35 % space after raises it 20.58 pt more.
- The rest (whole-point baselines, the steps between paragraphs) follows the rules
  `testing/powerpoint-probes/text-metrics` measured.

`crates/typeslides-text/tests/anchored_spacing_probe` lays every box out
again and holds each of its 504 baselines within half the PDF's grid of PowerPoint's.
