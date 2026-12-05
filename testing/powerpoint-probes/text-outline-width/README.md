# Text outline width probe

Settles the width PowerPoint draws a text outline (`a:rPr/a:ln`) at when it states no `w`. The PDF
PowerPoint saves states no width for a text outline at all, so the outline is read from pictures
PowerPoint draws itself.

```bash
./run.sh [<copy-dir>]
```

`make_deck.py` writes `outline.pptx` over the masters of `testing/fixtures/writer/05_charts.pptx` as
commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it (`../probe_deck.py`): one slide of five
text boxes, each a 200 pt Arial `H` with no fill and a solid black outline with no `w`, `w="6350"`,
`w="9525"`, `w="12700"` or `w="25400"`. `run.sh` has PowerPoint save each box as a PNG picture
(`save as picture`) under the PowerPoint lock, and `read.py` (Pillow) writes `readings.json`: each
picture's size and the ink its outline lays down, and the stated width whose ink the unstated
outline's comes nearest.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.2; pictures about 4.6 px per point.

| Outline | Ink |
| --- | --- |
| no `w` | 10507.8 |
| `w="6350"` (0.5 pt) | 7015.6 |
| `w="9525"` (0.75 pt) | 10510.4 |
| `w="12700"` (1 pt) | 17498.8 |
| `w="25400"` (2 pt) | 31463.6 |

A text outline that states no width is drawn at 0.75 pt: its ink is the 0.75 pt outline's within
0.03 %, and every other stated width lays down at least a third less or more.
