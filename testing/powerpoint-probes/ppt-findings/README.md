# PowerPoint findings probe

Settles the drawing and layout rules the VRT against PowerPoint (`testing/vrt`, `--against
powerpoint`) left open after `vrt-variants`: text boxes written on the first slide of
`kinsoku-strict.pptx` (its other slides hidden), and copies of chart and placeholder fixtures
with one setting changed, drawn by PowerPoint and read back from its PDF and its 96 dpi PNG.
`make_decks.py` reads the fixtures under `testing/fixtures/` as commit
`f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds them (`FIXTURES_COMMIT`).

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes the decks and `boxes.json` (where each text box stands); `run.sh` has
PowerPoint draw them through `testing/reference render` and `read.py` (PyMuPDF and Pillow) writes
`readings.json`. Every text box has no insets and is anchored at the top, so a baseline read
from the PDF is its distance below the box's top.

| Probe | Decks | What is read |
| --- | --- | --- |
| `line-metrics` | `lm-*`: two lines at 12, 18, 24, 36, 48 and 60 pt in Noto Sans CJK KR (Korean with the Latin face Noto or Arial, Japanese, underlined, Latin letters), Malgun Gothic, Calibri and Arial | each line's baseline below the box |
| `mixed-sizes` | Calibri at 20 and 24, 24 and 20, 12 and 36, 36 and 12 pt on one line; 24 pt on a second line; Noto at 20 and 24; 12 pt Calibri beside 36 pt Noto | each line's baseline below the box |
| `scripts` | `scripts-12`, `-24`, `-48` (Calibri), `-noto-24`: runs raised by 10, 30, 50 and 100 % and lowered by 10, 25, 40 and 50 %; `scripts-lines`: shifted runs on a first line, and a line of a raised run alone | each shifted run's size, how far it stands from the line, and where the next line stands |
| `label-key` | `writer/05_charts.pptx`'s column chart with every label part stated, the legend key on, at 9, 14 and 20 pt, with the category, and with the key off | the keys' squares and the labels' text |
| `numfmt` | `writer/chart-scale.pptx` slide 4 with its `#,##0.0` label format beside every part stated, the category shown too, linked to the source, on the first series alone, and as it is (`c:showVal` alone) | the labels' text |
| `placeholder` | `inherit-latin.pptx` with its filled, outlined title and filled body stating no geometry; and the master given a title placeholder drawn as an ellipse, its layout holding none | the fill colours and the outline in the boxes |
| `vertical-forms` | an `eaVert` box a face (Malgun Gothic, Yu Gothic, Noto Sans CJK KR and JP, Batang, Microsoft YaHei) of `日「日」日、日。日，日ー日（日）日` at 24 pt | the code point each character's glyph names in the PDF |
| `latin-breaks` | `writer/34_creative_portfolio.pptx` (master styles stating `latinLnBrk="0"`, no default text style) with 150 pt text boxes of an English and a Korean-and-English paragraph at 18 pt, `latinLnBrk` stated nowhere, `1` and `0` on the paragraph, `0` in the box's list style; and with a default text style stating `0`, `1` and nothing, and the master's styles stating `1` | each box's lines |
| `glyph-fallback` | `glyph-*`: one character a paragraph (circled and parenthesised numbers, symbols, arrows, math, CJK symbols) in Arial, Calibri and Times New Roman runs, in English, Korean, Japanese and Chinese; numbers `circleNumDbPlain` | the face each character is drawn in |
| `glyph-signs` | `glyph-signs-*`: 203 geometric shapes, lines and blocks, arrows, technical signs, suits, dingbats and punctuation marks, one a paragraph, in English runs of Arial, Calibri, Cambria, Consolas, Georgia, Times New Roman and Verdana, and in Calibri with Malgun Gothic in the East Asian slot or in Korean | the characters each face drew |

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, PNGs by pdftocairo 25.12.0; the 35 decks
took 415 s, PowerPoint and the reference tool's build together.

- **Line metrics**: each face's first baseline stands at 1.2 of the size split by its win
  ascent and descent, in whole points: Calibri 11, 17, 22, 34, 45 and 56 pt below the box for
  12 to 60 pt, Arial 12, 18, 23, 35, 47 and 58, Malgun Gothic 12, 18, 24, 35, 47 and 59, Noto
  Sans CJK KR 12, 17, 23, 35, 46 and 58, which only version 2.004's descent (288 units) gives:
  version 1.004 in `~/Library/Fonts` (320 units) sets 34 at 36 pt. A run of Korean or Japanese
  with the Latin face Arial stands where Noto alone stands, underlined or not.
- **Mixed sizes**: the largest run on a line sets its box, in its own face, both where the line
  stands and the step to the next: 20 and 24 pt stand at 22 pt as 24 pt alone does, the next
  20 pt line at 48; 12 pt Calibri beside 36 pt Noto at 35 pt, Noto's own.
- **Scripts**: a shifted run is drawn at two thirds of its size (8, 16 and 32 pt for 12, 24 and
  48 pt). A raised run stands the shift's share of its stated size above the line, in whole
  points (12 pt: 1, 4, 6, 12; 24 pt: 2, 7, 12, 24; 48 pt: 5, 14, 24, 48 for 10, 30, 50, 100 %),
  a lowered one that share less a point below it (12 pt: 0, 2, 4, 5; 24 pt: 1, 5, 9, 11; 48 pt:
  4, 11, 18, 23 for 10, 25, 40, 50 %); Noto at 24 pt as Calibri. A shifted run beside full-size
  text leaves its line where it stood, and a line of a raised run alone stands as a line of
  two thirds the size.
- **Label keys**: a key is a square 0.549 of the label's size (4.94, 7.69 and 10.98 pt at 9,
  14 and 20 pt) in the series' colour, centred on the line. The label is placed as a box of the
  key, 1.5 pt and its text, the key at its left edge, and its text starts half a key and 2.25 pt
  past the key's right edge.
- **Label number formats**: `#,##0.0` draws `18.0` once every part is stated, the category shown
  or not, and on the series' own labels; linked to the source it draws `18`; beside `c:showVal`
  alone, where every other part is shown, it draws `18`.
- **Placeholders**: a placeholder whose slide, layout and master state no geometry draws its
  words alone, neither its fill nor its outline; so does one whose layout holds no placeholder to
  pair with, though the master's title is an ellipse.
- **Glyph fallback**: a character a Latin run's face lacks is drawn from Cambria Math where it
  holds it (`①`, `⑳`, `∀`, `℃` in Arial and Times New Roman), else from the CJK faces of the
  glyph links (`⑴`, `※`, `㈜` in Malgun Gothic or Batang), else from faces of this machine
  (Segoe UI Symbol, Apple Color Emoji, a user's Noto Sans KR). A run in Korean, Japanese or
  Chinese takes that language's face first (`①` in Malgun Gothic, MS PGothic, SimSun and
  PMingLiU), and Cambria Math still for `∀` and `℃`. `circleNumDbPlain` numbers follow the same
  rule in their first run's face: Cambria Math under Arial and Times New Roman, Calibri's own,
  Malgun Gothic in Korean.
- **Signs** (PowerPoint 16.114): an arrow, a line, a block or a geometric shape the run's face lacks
  comes from Arial after a face without serifs (Calibri, Verdana) and from Times New Roman after one
  with them (Cambria, Georgia), where these hold it: `■ ▬ ▲ ► ▼ ◄ ◘ ◙ ═ ║ ▀ █ ░ ▒ ▓`. Cambria Math is
  next (`⇐` to `⇕`, `⇦`, `↵`, `⌘`, `⏎`, `△`, `▭`, `❶`), then faces of this machine: Apple Color Emoji for the
  characters that are emoji (`▶ ◀ ◼ ☀ ☑ ➡`), Segoe UI Symbol for the rest (`◆ ▷ ◉ ☒ ✚`). In Korean, or
  with Malgun Gothic in the East Asian slot, the shapes, suits and `↔` to `↙` are asked of Malgun Gothic
  first and the run's Latin face is passed over: `■` and `◆` are Malgun Gothic's, `►` and `◦` Arial's
  though Calibri holds `◦`.

- **Vertical forms**: the faces differ. Malgun Gothic and Microsoft YaHei draw every mark in
  its vertical form (the PDF names U+FE41, U+FE42, U+FE11, U+FE12, U+FE10, U+FE35, U+FE36), Batang
  too by its outlines. The names alone do not tell the other faces' forms, since the PDF names a
  glyph by the lowest code point mapping it; `vertical-text`'s `forms` reads them from the ink and
  settles the rule. `vertical-forms` was drawn in a second session of 13 s.
- **Upright columns**: on the feature deck's `text/vertical-pitch` slide, runs naming Arial and Noto Sans
  CJK KR stand their columns 19 and 24 pt from the right inset at 18 and 24 pt, by Noto's centre
  (0.436), and their glyphs centred 0.38 of the size short of that, the middle of the ideographic
  em box Noto's `BASE` table states (`ideo` at -120 of 1000 units).

- **Latin breaks**: a text box breaks inside a word at the character that fills the line
  (`comprehensive doc|umentation`, `everythi|ng`) where nothing but the master's other style
  states `latinLnBrk` (`0` there, or `1`) and the presentation has no default text style, and
  where the paragraph or a default text style states `1`. The paragraph's or the list style's `0`,
  a default text style's `0`, and a default text style stating nothing keep the words whole. A
  Korean paragraph keeps `extraordinarily` whole even under `latinLnBrk="1"`. The five decks took
  76 s in a third session.

`readings.json` holds every reading. The rules that `typeslides-render`, `typeslides-text`,
`typeslides-model` and `testing/vrt` follow name this folder beside the test pinning each.
