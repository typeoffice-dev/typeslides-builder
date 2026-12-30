# Text metrics probe

Settles the text rules the VRT against PowerPoint left open (`testing/feature-deck/vrt-findings.md`
on `int/feature-deck`, F1 and F2): which runs PowerPoint kerns, where it draws the baselines of
a stack of lines, where it draws a line set in more than one face, and how it rounds a baseline
near a half point and a line spacing. Text boxes over `kinsoku-strict.pptx`'s masters, with every `kern` its styles
state removed, are drawn by PowerPoint, saved as PDF and read back glyph by glyph.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [deck ...]
```

Naming decks (`breaks`, `mixed`, ...) has PowerPoint draw only those; the readings of the others stay
as they are. The decks are written over `kinsoku-strict.pptx`'s masters as the commit `make_decks.py`
names holds it.

`make_sizes.py <out-dir>` writes the deck `sizes` and `sizes.json`, what each of its boxes states.

`make_decks.py` writes `kerning.pptx`, `kerning-faces.pptx`, `pitch.pptx`, `mixed.pptx`, `breaks.pptx`,
`rounding.pptx`, `rounding-deep.pptx`, `rounding-pct.pptx` and `boxes.json`; `run.sh` has PowerPoint draw them through `testing/reference render`, and `read.py`
(PyMuPDF, uharfbuzz and fontTools) writes `readings.json`: every glyph's origin, the share of the
face's kerning each line shows, every baseline beside where the rules below put it, and the
vertical metrics of every face the decks name (`faces`). Every probe box has no insets and is
anchored at the top, except the copy of feature-deck slide `text/scripts`.

| Deck | Boxes | What is read |
| --- | --- | --- |
| `kerning` | Calibri, Noto Sans CJK KR and Noto Serif CJK KR at 10, 12 and 28 pt; `kern="1200"` on the run (`run`), in the box's list style (`style`), or nowhere (`none`); one line a language (en-US, ko-KR, ja-JP, zh-CN, zh-TW) | each glyph's origin, against the face's advances with its kerning off and on |
| `kerning-faces` | the Latin line at 28 pt, `run` and `none`, in Yu Gothic, Noto Sans, Meiryo, Arial, Malgun Gothic, Verdana and Noto Sans CJK KR | the same |
| `mixed` | stacks of three to eight one-line paragraphs: every face alone (Calibri, Arial, Noto Sans, Noto Sans CJK KR, Malgun Gothic, Yu Gothic, Meiryo, Microsoft JhengHei); runs naming a Latin and an East Asian face (Calibri, Arial or Noto Sans with Noto Sans CJK KR; Calibri with Malgun Gothic, Yu Gothic, Meiryo or Microsoft JhengHei; Arial with Meiryo) holding Han, Latin or both, at the sizes from 10 to 72 pt where the candidate rules disagree, at 100 % and, for Han, 90 and 150 %; Hangul in runs whose East Asian face lacks it; on Calibri with Noto Sans CJK KR, the paragraph mark in another face, `<a:br/>`, wrapping, two runs on one line and lines of one and two faces in turn | each line's baseline and the faces the PDF draws it in |
| `breaks` | three lines in Arial, Malgun Gothic (`한x`), Yu Gothic, Microsoft YaHei or Microsoft JhengHei (`文x`), one ended by an `<a:br>` whose run names another face: Arial text breaking in each East Asian face, each East Asian face's text breaking in Arial, and each face breaking in its own; the break ending the box's first line (`Tx <a:br/> Ty`, then `Tx`) or its second (`Tx`, then `Tx <a:br/> Ty`); 12, 20, 32 and 54 pt at 80, 100 and 150 % | each line's baseline and the faces the PDF draws it in |
| `pitch` | ten single-spaced paragraphs of Calibri and of Noto Sans CJK KR at 10, 12, 18 and 28 pt, at 100, 90 and 150 %; the same lines broken by `<a:br/>` and by wrapping; boxes 0.1, 0.37 and 0.73 pt lower; Han lines whose run names Calibri as its Latin face, alone and after a Calibri line, at 12 to 60 pt; `text/scripts` | each line's baseline |
| `rounding` | three one-line paragraphs in Malgun Gothic, Meiryo, Arial, Calibri, or Han in a Calibri + Noto Sans CJK KR run, at every size from 10 to 72 pt in hundredths where the rule puts one of the three baselines from n + 0.490 to n + 0.502 | each line's baseline |
| `rounding-deep` | 15 to 28 single-spaced lines at half-point sizes `mixed` read near a half (Calibri + Noto Sans CJK KR 20.5 pt, Arial 14.5 pt, Arial + Noto Sans CJK KR 16.5 and 27.5 pt, Calibri + Yu Gothic 15.5 pt, Calibri + Malgun Gothic 18.5 pt, Yu Gothic 24.5 pt) | each line's baseline |
| `rounding-pct` | boxes `mixed` drew on n + 1 from just below n + 0.5, at spacings from 100 % down to 99.950 % in steps of 0.001 %; fifteen Calibri lines at 24 pt at spacings from 95 to 101 % in steps of 0.05 % | each line's baseline |
| `sizes` | 61 boxes of one line set three times: `Hx` in Arial at 72 pt beside `Hx` in Meiryo at 24 to 72 pt, in either order, and the other way round; `Hx` in Arial ended by a paragraph mark or a break in Meiryo at 12 to 96 pt, alone and with a smaller run before or after it; spaces in another size or face, between words and where a line wraps; runs naming Arial and Meiryo as their Latin and East Asian faces | each line's baseline |

## Pairs

Every string repeats pairs the face's kerning moves, so a line's span differs from the unkerned
one by many times the PDF's 0.24 pt grid. The values are HarfBuzz's, in thousandths of the em:

| Face | Pairs |
| --- | --- |
| Calibri | AV -43, To -89, Wa -35, Yo -75 (of 2048: -89, -182, -71, -153) |
| Noto Sans CJK KR 2.004 | AV -15, To -74, Wa -18, Yo -46; べて -40, アノ -90, すへ -70; ア、 -100, す。 -100 |
| Noto Serif CJK KR 2.003 | AV -132, To -73, Wa -79, Yo -100; アノ -80, すイ -90, アイ -90; ア、 -80, す。 -80 |
| Yu Gothic | AV -82, To -215, Wa -72, Yo -154 (of 2048) |
| Noto Sans | AV -40, To -70, Wa -20, Yo -50 |
| Meiryo, Malgun Gothic, Verdana | AV -59, -126, -60; To -219, -228, -220 (of 2048) |

Both Noto CJK faces kern Latin, Greek and Cyrillic letters, punctuation, kana against kana and kana
against `、` `。` `，` `．`; neither kerns a Hangul or a Han pair, and of the CJK faces PowerPoint
ships, Malgun Gothic, MS Gothic, Microsoft YaHei and DengXian kern no CJK pair either. So the
Korean, Simplified and Traditional Chinese lines test the Latin and kana pairs inside runs of those
languages, and the Hangul and Han lines (28 pt) show that nothing else moves: their glyphs stand
within 0.002 em of their advances, so neither `palt` nor `halt` is applied, with `kern` stated or
not.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1; the four decks took 80 s.

### Kerning

PowerPoint kerns a run at or above the size `kern` names, from the run or from the box's list
style alike, and never where no level states it. What it kerns with depends on the face: the
TrueType `kern` table whenever the face has one, and the GPOS `kern` feature only in a face that is
not East Asian. The run's language changes nothing: every box drew its five or four language lines
glyph for glyph alike.

Share of the face's kerning each line shows, the same in every language (1 is the face's kerning,
0 none; the 10 pt Latin lines read up to 0.06 from the grid):

| Face | Lines | 10 pt, any arm | 12 pt `run` / `style` | 12 pt `none` | 28 pt `run` / `style` | 28 pt `none` |
| --- | --- | --- | --- | --- | --- | --- |
| Calibri | Latin | 0.06 | 0.98 | -0.02 | 1.01 | 0.01 |
| Noto Sans CJK KR | Latin | 0.06 | 0.03 | 0.03 | -0.01 | -0.01 |
| Noto Sans CJK KR | kana, kana and punctuation | 0 | 0 | 0 | 0 | 0 |
| Noto Serif CJK KR | Latin | -0.01 | 0.01 | 0.01 | -0.01 | -0.01 |
| Noto Serif CJK KR | kana, kana and punctuation | 0 | 0 | 0 | 0 | 0 |

At 28 pt, Latin line, `run` and `none`:

| Face | `kern` table | GPOS `kern` | CJK code pages | `run` | `none` |
| --- | --- | --- | --- | --- | --- |
| Arial | yes | yes | none | 1.01 | 0.00 |
| Meiryo | yes | yes | Japanese | 1.01 | 0.01 |
| Malgun Gothic | yes | no | Korean | 1.06 | 0.01 |
| Verdana | yes | no | none | 1.05 | 0.00 |
| Noto Sans | no | yes | none | 0.98 | -0.03 |
| Yu Gothic | no | yes | Japanese | 0.01 | 0.01 |
| Noto Sans CJK KR | no | yes | Japanese, Chinese, Korean | -0.01 | -0.01 |

No face here tells two readings of 「East Asian」 apart: every face kerned by GPOS alone that
PowerPoint left unkerned both carries CJK code pages in `OS/2` and holds `hani` and `kana` scripts
in its GPOS. Meiryo's table and GPOS give the tested pairs the same values, so
its line does not say which of the two PowerPoint read.

F1 is this rule: Noto Sans CJK KR has no `kern` table, so PowerPoint sets べて unkerned at any size
and in any language, and sets its Latin letters unkerned too.

### Line pitch

A single-spaced stack in one face steps by 1.2 of the size times the percent, from a first
baseline an ascender below the block's top (`first_baseline_offset_pt`). PowerPoint draws each
baseline on the whole point below the block's top nearest to where the steps put it, a half going
down the page, counted from the block (the box's top plus its top inset), not from the page: boxes
moved down by 0.1, 0.37 and 0.73 pt drew the same whole points below their tops. The rounding does
not carry from line to line; each line's exact place is rounded on its own. Breaks inside a
paragraph and wrapped lines stand where paragraphs do.

The PDF then places each baseline on a grid of 0.24 pt (1/300 in) from the page's foot: PowerPoint
writes every line as `0.24 0 0 0.24 x y cm` with its text at whole units of that grid. This moves
a baseline by at most 0.12 pt from its whole point and is the export's, not the layout's: the
steps of 13.92, 15.12 and 14.16 pt at 12 pt are whole-point steps of 14, 15 and 14 seen through it.

So Calibri at 12 pt, first baseline 11.232 and pitch 14.4, draws 11, 26, 40, 54, 69, 83, 98, 112,
126 and 141 pt below the block; the PDF shows 10.88, 26.0, 39.92, 54.08, 68.96, 82.88, 98.0,
111.92, 126.08 and 140.96 below a box at 10 pt. The rule predicts all 400 baselines of the
single-face boxes (Calibri and Noto Sans CJK KR, 10 to 28 pt, 90, 100 and 150 %, paragraphs,
breaks, wrapping, moved boxes) exactly (`readings.json`, `pitch`, `predicted`).

A line of Han letters whose run names Calibri as its Latin face and Noto Sans CJK KR as its East
Asian face stands at the share the rule of `Mixed faces` gives those two faces, 0.94146, alone or
after a Calibri line, at 12 to 60 pt; with it the rule places all 99 baselines of those boxes and of
the `text/scripts` copy, whose second to fifth lines are such runs. Calibri's share moved a quarter
of the way toward Noto Sans CJK KR's (0.9423) misses 13 of the 99, Calibri's own share 14.

F2 is this case, not a grid: PowerPoint's 12 pt `text/scripts` column steps 14, 15 and 14 whole
points from its Korean line on because those lines stand at the mixed share.

### Mixed faces

A line takes its share of the single line above the baseline from a set of faces: those its glyphs
are drawn in, and the Latin face of the mark that ends it. That mark is the paragraph mark on a
paragraph's last line (its `<a:endParaRPr>`, else the last run's properties) and the `<a:br>` on a
line a break ends (its own run properties); a line that wraps ends in no mark and adds no face. A
face the run names but draws nothing in does not count: Latin text in a run whose East Asian face
is Noto Sans CJK KR stands at Calibri's share, and Hangul in a Calibri run whose East Asian face is
Yu Gothic or Meiryo, drawn in Malgun Gothic, stands at Calibri with Malgun Gothic.

Each face splits its own single line (1.2 of the size) at its own share, its ascent over its
ascent and descent: `usWinAscent` and `usWinDescent`, or the `OS/2` typo values for a face that
sets `USE_TYPO_METRICS` (Noto Sans, typo 0.94185 against win 0.88795; its single boxes settle it).
The line takes the largest part above the baseline and the largest part below among its faces, and
its share is 1.2 times the part above over the sum of the two:

```
share(face) = 1.2 * ascent / (ascent + descent)
above = max share(face)          below = max (1.2 - share(face))
line share = 1.2 * above / (above + below)
```

Two faces give, for example, Calibri with Noto Sans CJK KR 0.94146, with Malgun Gothic 0.94573,
with Yu Gothic 0.92233, with Meiryo 0.87208, with Microsoft JhengHei 0.94337; Arial with Noto Sans
CJK KR 0.96350 and with Meiryo 0.88109; Noto Sans with Noto Sans CJK KR 0.94597. The line's share
then places its baseline exactly as a single face's does (`Line pitch`), at 90, 100 and 150 %, on a
first line and on later lines, and next to lines of other faces.

Baselines of `mixed.pptx` each rule places on the point PowerPoint drew (`readings.json`,
`mixed_rules`; whole-point sizes, then half-point sizes):

| Rule | Faces | Missed of 3490 | Missed of 662 |
| --- | --- | --- | --- |
| largest parts | drawn and the ending mark's Latin face | 0 | 72 |
| largest parts | drawn and each run's Latin face | 26 | 95 |
| largest parts | drawn and both faces of the ending mark | 327 | 119 |
| largest parts | every face the runs name | 353 | 142 |
| largest parts | drawn only | 538 | 147 |
| largest parts, `hhea` values | drawn and the ending mark's Latin face | 214 | 140 |
| largest parts, win values for Noto Sans | drawn and the ending mark's Latin face | 346 | 164 |
| the run's share moved a quarter of the way up, two thirds down | drawn and the ending mark's Latin face | 181 | 121 |
| the first run's Latin face alone | | 693 | 155 |
| largest win ascent and descent in em | drawn and the ending mark's Latin face | 1057 | 247 |

The boxes that tell the face sets apart, at 36 pt, whole points below the block:

| Box | Drawn in | Baselines | Share |
| --- | --- | --- | --- |
| Han, Calibri + Noto run, paragraph mark in Noto | Noto | 35, 78, 121, 164, 207, 251, 294, 337 | Noto's, 0.96133 |
| Han in a Noto run, paragraph mark Calibri + Noto | Noto | 34, 77, 120, 163, 207, 250, 293, 336 | both, 0.94146 |
| Han, Calibri + Noto run, wrapped into one paragraph | Noto | 35, 78, 121, 164, 207, 251, 294, 336 | Noto's, the last line both |
| Latin, Calibri + Noto run, `ko-KR` | Calibri | 34, 77, 120, 163, 207, 250, 293, 336 | Calibri's, 0.936 |

`Hxg` in a Calibri run beside a Microsoft JhengHei run stands at 11, 23 and 45 pt below the block
at 12, 24 and 48 pt, the points `crates/typecore-text/src/text_block/mixed_line_tests.rs` pins;
the rule gives 0.94337 there.

### Mixed sizes

Faces at different sizes on one line each split the single line of their own size, and the line takes the largest part
above the baseline and the largest part below, in points:

```
above = max size * share(face)      below = max size * (1.2 - share(face))
height = 1.2 * max size             baseline = height * above / (above + below)
```

Arial's share is 0.97238 and Meiryo's 0.84805. PowerPoint 16.114 (build 16.114.26101123) stands the three lines of a box
where the rule does, to the point, in all 61:

| Line | Baselines, pt below the block |
| --- | --- |
| Arial 72 with Meiryo 24 or 36, in either order | 70, 156, 243 |
| with Meiryo 48 | 70, 156, 242 |
| with Meiryo 54 | 68, 154, 241 |
| with Meiryo 60 | 66, 153, 239 |
| with Meiryo 64 | 65, 152, 238 |
| with Meiryo 68 | 64, 151, 237 |
| with Meiryo 72 | 63, 150, 236 |
| Meiryo 72 with Arial 24 to 60 | 61, 147, 234 |
| with Arial 64 | 61, 148, 234 |
| with Arial 68 | 62, 149, 235 |

The mark that ends a line adds its Latin face at the size of the line's last run, whatever its own: Arial 72 before a
paragraph mark or a break in Meiryo stands at 63, 150 and 236 with the mark at 12, 24, 48, 72 and 96 pt, and at 70, 156 and
243 with a run of Arial 24 between them. A mark's size makes no line higher: Arial 48 before a mark in Arial 72 stands at 47,
104 and 162.

A space counts with the Latin face and the size of its run, between words and at the end of a line, wrapped or not: Arial 48
with a space at 72 stands at 70, 156 and 243, and with a space in Meiryo 48 at 42, 100 and 157.

### Breaks in another face

The rule of `Mixed faces` holds for a line an `<a:br>` in another face ends, at 80 % as at 100 %
and 150 %: the line takes the share of the face its text is drawn in with the break's Latin face,
and the line after it the share of its own faces, so it stands where the steps from its own share
put it. All 936 baselines of `breaks.pptx` (312 at each spacing) stand on the point the rule puts
them (`readings.json`, `breaks_rules`):

| Rule | Faces | Missed of 936 |
| --- | --- | --- |
| largest parts | drawn and the ending mark's Latin face | 0 |
| the run's share moved a quarter of the way up, two thirds down | drawn and the ending mark's Latin face | 10 |
| the line lifted from the break's share toward the text's, the first line up to 100 %, a later line at 100 % only, the lines after it in place | text's face | 15 |
| largest win ascent and descent in em | drawn and the ending mark's Latin face | 20 |
| largest parts | drawn only (the break adds nothing) | 24 |
| largest parts, `hhea` values | drawn and the ending mark's Latin face | 46 |

At 80 % a line whose descent is under a quarter of the pitch keeps its descent below the baseline,
so the break's face moves it there too: Malgun Gothic text breaking in Arial at 54 pt stands its
second line at 91 pt below the block, where Malgun Gothic with Arial (0.97418) puts it, and not at
the 92 pt Malgun Gothic alone (0.98194) gives; seven baselines at 80 % and seventeen at 100 % move
this way. At 150 % no line here moves: every face's part below the baseline is under 0.3 of the
size, so the part a line keeps below it is the quarter of the pitch whatever its share.

### Rounding near a half

At any size, a baseline whose offset the rule of `Line pitch` puts from n + 0.490 to n + 0.502 below
the block is drawn on n or on n + 1, and no rule tried says which; everywhere else the rule (held to
the hundredth, then the nearest whole point) places every baseline read. `rounding.pptx` reads 3309
baselines at sizes in hundredths chosen to put one line of each box in that band: the rule misses 283,
every one inside it, drawn on n from as high as n + 0.50193 (Meiryo at 61.73 pt, third line) and on
n + 1 from as low as n + 0.49064 (Calibri at 71.49 pt, third line). Whole-point sizes are not apart:
Calibri draws its third line at 61 pt (n + 0.496) on n and its fifth at 36 pt (n + 0.496) on n + 1.
Within `mixed.pptx` the whole-point sizes happen to fit the rule (3490 of 3490) and the half-point
sizes miss 72 of 662, all in the band.

What the readings rule out:

- A share held constant over sizes, with any fixed threshold. Calibri with Noto Sans CJK KR draws its
  third line on n at 20.5 pt and on n + 1 at 61.5 pt, and Arial with Noto Sans CJK KR its third line
  on n + 1 at 16.5 pt and its first on n at 27.5 pt; each pair's boundary is the same share (193/205
  and 53/55), and the first pair needs the offsets above the rule's, the second below.
- Any rounding of the offset alone. Malgun Gothic's first line at 55.5 pt (n + 0.49758) goes to
  n + 1 and Meiryo's at 39.5 pt (n + 0.49785) to n. Calibri's third lines at sizes 0.3 pt apart stay
  on n up to n + 0.49976 from 46.31 to 49.91 pt and go to n + 1 from n + 0.49392 at 35.22 pt.
- An error in the pitch: in stacks of 15 to 28 lines (`rounding-deep.pptx`) every line whose offset
  falls at the same fraction is drawn the same way, however deep in the stack.
- Shares held to powers of two or of ten; the size held to twips or to pixels at 96 to 2400 dpi; the
  ascent, alone or with the pitch, held to 1/n pt (n to 4096) or to the EMU; each face's ascent and
  descent held to 1/n pt at the size before the faces combine; hundredths or twips at every step;
  rounding on the page instead of the block. The closest, the ascent held to 1/200 pt, misses 195 of
  the 7291 band and non-band baselines of single-spaced boxes, against 392 for the rule.

### Line spacing

A stated line spacing is laid out at the nearest whole percent, a half going up: of fifteen Calibri
lines at 24 pt, every baseline at spacings from 95 to 101 % in steps of 0.05 % stands where the whole
percent puts it (95.5 % as 96 %, 100.5 % as 101 %), where the stated percent misses up to 14 of the 15;
and every box at 99.950 to 99.999 % stands where 100 % puts it (`rounding-pct.pptx`, 2784 baselines).

`readings.json` holds every reading.
