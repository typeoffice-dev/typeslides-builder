# Joined runs probe

Settles which neighbouring runs PowerPoint kerns the letters of across their boundary.

```bash
python3 -I make_deck.py <out-dir>       # joined-runs.pptx and cases.json
# PowerPoint saves the deck as <pdf-dir>/joined-runs.pdf
python3 ../letter_places.py <out-dir>/cases.json <pdf-dir> readings.json
```

| Deck | Holds |
| --- | --- |
| `joined-runs` | 7 slides. A line of kerned pairs at 24 pt in Times New Roman, in Arial and in Calibri: in one run, kerned and not, and cut at its pairs into runs that alternate between two statements of their properties, the same or apart in one of 29 values of an attribute or an element; then the pairs in cells whose columns hold the line only where it is kerned across its runs, and lines that fill their column |

`readings.json` holds each box and cell as it is stated with the baseline, the letters and the places of each of its lines.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6. The three faces answer alike.

- Two letters on either side of a run's end are kerned as within a run where both runs have one face, one size, one weight
  and one slant, and both are kerned (`kern` states a size no larger than theirs).
- What the runs state besides parts no pair: `err`, `dirty`, `noProof`, `lang` (`de-DE`, `ko-KR`, none), `altLang`, a
  colour, a gradient, `u`, `strike`, a highlight, an outline, a shadow, a click, the East Asian and the complex face,
  `spc`, which each run adds to its own letters, and `cap="all"`, whose capitals are the pairs.
- What parts them: `b`, `i`, a size of 20 or 23.5 pt beside 24, `kern="0"` or a `kern` over the size in one of the two, and
  `baseline`.
- A space in a run of a language read from the right is no neighbour of the Latin letter after it.
- Lines break and are filled by the same widths: in a column of 148 pt `nn AVAVAVAV` in Times New Roman stays on one line,
  146 pt long, with a run for each of its letters, and breaks where every other run is bold.
- Calibri draws `ff` as two letters, kerned by 0.23 pt at 24 pt, within one run and across two.
