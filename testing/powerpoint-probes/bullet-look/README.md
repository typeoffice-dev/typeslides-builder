# Bullet look probe

Settles what a bullet takes from the first run beside it, and what PowerPoint draws of a bold run whose family has no bold
cut.

```bash
python3 -I make_deck.py <out-dir>       # bullet-look.pptx, faces-without-bold.pptx and cases.json
# PowerPoint saves each deck as <pdf-dir>/<deck>.pdf
```

| Deck | Holds |
| --- | --- |
| `bullet-look` | 5 slides, 153 boxes. Characters and automatic numbers with a `buFont`, with `buFontTx` and with neither, beside a first run of 13 looks; a bold space, break, tab and field before the words; looks the list style states |
| `faces-without-bold` | 4 slides, 120 boxes. A word in 22 families, plain, bold, slanted and both, at 20 pt; a word in Calibri Light and in Calibri at eight sizes from 10 to 40 pt, plain and bold |

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6. The faces, sizes, colours and pens are read from the pages
PowerPoint saves.

### Bullets

- A character (`a:buChar`) is drawn in the face `a:buFont` names, and in the first run's under `a:buFontTx` or where
  nothing names one. It stands upright and of the plain weight, whatever the first run or the list style states.
- An automatic number (`a:buAutoNum`) is drawn in the first run's face whatever `a:buFont` names, bold and slanted as that
  run is, by its own statement or by the list style's.
- Both take the first run's size and colour, its outline and its shadow. Neither takes its underline, strike, small
  capitals, script, tracking or highlight.
- The first run is the one that stands first in the paragraph: a space, a line break, a tab and a field count.

### Bold without a bold cut

- The plain letters are filled and their outlines stroked in the same colour, with sharp corners, by a pen of 0.12 pt and
  2 % of the size: 0.32 pt at 10 pt, 0.40 at 14, 0.48 at 18, 0.52 at 20, 0.60 at 24, 0.68 at 28, 0.76 at 32, 0.84 at 36
  and 0.92 at 40. The letters are drawn lower by 1/1.02.
- It is so in Calibri Light (slanted too), Yu Gothic Light and Medium, Malgun Gothic Semilight, Microsoft YaHei Light,
  Franklin Gothic Medium and Book, Aptos Light, Gabriola, Century, Yu Mincho, SimSun, Gulim, Lucida Console, Wide Latin and
  Wingdings. Arial Black and Aptos Black are drawn as they are. Calibri, Yu Gothic, Malgun Gothic and Aptos have a cut.
- The letters advance by widths of their own: `Hamburg nn` at 20 pt takes 87.81 pt in place of 89.19 in Calibri Light, 94.37
  of 96.02 in Yu Gothic Light, 98.77 of 100.6 in Yu Mincho, 101.62 of 103.6 in Gulim, 91.13 of 90 in SimSun, 106.36 of
  106.24 in Century, 95.5 of 95.37 in Franklin Gothic Medium and 191.88 of 191.63 in Wide Latin.
