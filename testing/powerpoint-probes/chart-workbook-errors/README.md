# Chart workbook errors probe

Settles what Excel stores for a workbook cell whose value is not a finite number, which spellings of
such a value Excel and PowerPoint read, and what PowerPoint draws for a chart point whose cached
value is spelled that way. `typeslides-pptx` writes a chart's embedded workbook from the cells the
chart's caches name (`crates/typeslides-pptx/src/xlsx.rs`); an authored chart whose values hold a
JavaScript `Infinity` or `NaN` reaches it as a non-finite `CellValue::Number`.

Two halves, each driving one application through a script of its own:

| Half | Files | Application |
| --- | --- | --- |
| Excel | `make_workbooks.py`, `excel-run.sh`, `excel-read.applescript`, `excel-chart.applescript` | Microsoft Excel, launched hidden (`open -g -j -a "Microsoft Excel"`) when it is not running, never brought to the front, never quit |
| PowerPoint | `make_decks.py`, `read.py`, `readings.json` | PowerPoint through `testing/reference render`, which takes the PowerPoint lock itself |

```bash
# Excel half: workbooks into Excel's container, then one workbook per run. Excel empties the
# container's tmp folder each time it launches, so start it first (excel-run.sh does that when it
# is not running) and write the workbooks after.
open -g -j -a "Microsoft Excel"
python3 -I make_workbooks.py ~/Library/Containers/com.microsoft.Excel/Data/tmp/typeslides-excel/<name>/in
./excel-run.sh <workbook.xlsx> <copy.xlsx> <rows> <columns>
osascript excel-chart.applescript <workbook.xlsx> <copy.xlsx> <rows>

# PowerPoint half
python3 -I make_decks.py ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<name>/decks
cargo run --manifest-path ../../reference/Cargo.toml -- render <decks>/s*.pptx --out <out> --repo-root <decks>
python3 -I read.py <decks> <out> readings.json
```

`excel-run.sh` opens a workbook this probe wrote, prints each cell of the first rows and columns as
`reference`, `formula`, `value` and `text`, and saves a computed copy under a new name so the file
Excel wrote can be read. The workbook that was written is never saved over, and the copy is closed
by name without a second save. When Excel stops at its repair prompt it prints `REPAIR` with the
prompt's text and answers No (the second button) so the next workbook can open.

## Results

Excel 16.114 (Korean interface) and PowerPoint 16.114, macOS 26.1.

- **A formula that overflows**: `10^400`, `EXP(1000)`, `9E307*10`, `-9E307*10` and `9E307+9E307`
  are stored as `<c r="B1" t="e"><f>10^400</f><v>#NUM!</v></c>`, the sign of an infinity is not
  kept. `SQRT(-1)` is `#NUM!` too, `0/0` and `1/0` are `#DIV/0!`, `NA()` is `#N/A`. AppleScript
  reads these cells as `missing value` with the text `#NUM!`. A formula that states the literal
  `1E308` or `1.7976931348623157E308` is past Excel's range and makes Excel ask to repair the
  workbook.
- **Numeric cells**: `<v>` holding `inf`, `-inf`, `INF`, `Infinity`, `NaN` or `nan` makes Excel ask
  to repair the workbook, which is what `xlsx.rs` wrote for a non-finite number. `1E+308` and
  `1.7976931348623157E+308` load as numbers, `1E+400` as the error `#NULL!`, `5E-324` as 0. A `<v>`
  of 255 or more characters makes Excel ask to repair (254 load; `1` followed by 300 zeros is how
  Rust's `{}` spells `1e300`); `1e300`, `1e-300` and `1.5e-7` load.
- **The specification**: [MS-OI29500] 18.3.1.96 says the `v` of a number cell is a double and an
  error cell (`t="e"`) holds one of `#NULL!`, `#DIV/0!`, `#VALUE!`, `#REF!`, `#NAME?`, `#NUM!` and
  `#N/A`; 18.10.1.60 (pivot caches) says Excel refuses `INF`, `-INF` and `NaN`. Both agree with the
  readings above. A chart cache `c:v` is `ST_Xstring`, so no schema rule covers it, and the
  PowerPoint readings below are what decides it.
- **The chart cache Excel writes** for a column series with an error cell (`excel-chart.applescript`
  over `errors.xlsx`): a `#NUM!`, `#DIV/0!` or `#VALUE!` cell is cached as `<c:v>0</c:v>`, a `#N/A`
  cell as `<c:v>#N/A</c:v>`, with `c:dispBlanksAs val="gap"`.
- **PowerPoint and a cache value** (`make_decks.py`, one deck per spelling of the second point of
  four): in a column chart with the value axis fixed at 0 to 40, `Infinity`, `-Infinity`, `INF`,
  `-INF`, `inf`, `NaN`, `#NUM!` and `#DIV/0!` make PowerPoint ask to repair the deck, so it draws
  none of them, and `Infinity` and `#NUM!` did the same with the axis automatic; a line chart with
  `Infinity` did the same (a
  line chart with `#NUM!` asks to repair the deck too). `#N/A`
  and a point left out of the cache draw the same in a column chart: three bars and a gap where the
  second stands, the data label of `#N/A` reading `#N/A`. In a line chart `#N/A` is drawn across
  (the line runs from the first point to the third, with no marker for the second), a point left
  out is a gap (the line runs from the third point to the fourth). `1E+308` and `1E+400` draw a bar
  thousands of pixels tall off the top of the plot (the label of `1E+400` reads `1.7977E+308`, the
  largest double), and an automatic value axis ignores them.
- **A cache value of 0** is what Excel caches for an error cell and what `typeslides-registry` writes for a
  non-finite authored value: PowerPoint opens the deck without a prompt and draws the point at 0 with the label
  `0`, in a column chart (a bar of no height) and in a line chart (the line runs through 0, with a marker).
  An authored deck with `Infinity` and `NaN` values opens in PowerPoint 16.114 without a prompt.
