# Extended chart simple-forms probe

Settles how PowerPoint for macOS writes the extended chart (`cx:`) elements the published schema
gives simple content, and whether it opens a deck that writes them as the schema says.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes each case from a corpus deck under `testing/corpus/decks/first-product`
(its docstring lists them). `run.sh` has PowerPoint open each deck and save a copy
(`../smartart-drawing/save_copy.applescript`) under the PowerPoint lock (`../lib/powerpoint.sh`,
which closes each deck on every way out),
records what `../cancel-dialog.applescript` found after each open, and `read.py` writes what the
saved copies hold into `readings.json`.

## Results

PowerPoint 16.113.4, macOS 26.1; one run, 149 s in PowerPoint. Every saved copy reads
`Microsoft Macintosh PowerPoint` in `docProps/app.xml`.

| Element | Schema | PowerPoint writes | The schema form |
| --- | --- | --- | --- |
| `cx:binSize` | `xsd:double` text | `<cx:binSize val="10" />` | PowerPoint stops at a dialog and saves an empty file |
| `cx:binCount` | `xsd:unsignedInt` text | `<cx:binCount val="5" />` | the same |
| `cx:axisId` | `cx:ST_AxisId` text | `<cx:axisId val="0" />` | the same |
| `cx:separator` | `xsd:string` text | `<cx:separator>, </cx:separator>` | (is the schema form) |
| `cx:v` | `xsd:string` text | `<cx:v>Days</cx:v>` | (is the schema form) |

So `cx:binSize`, `cx:binCount` and `cx:axisId` hold their value in a `val` attribute, which is
the only form PowerPoint opens; `cx:separator` and `cx:v` hold it as text, as the schema says.
`typeslides-model` declares the first three with `value_attr = "val"`
(`crates/typeslides-model/src/schema/cx/`): they read either form and write the `val` form.
