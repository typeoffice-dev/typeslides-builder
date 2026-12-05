# Saved parts probe

Settles what PowerPoint for macOS writes when it saves a deck holding chart style modifier
lists, an ink content part, or extended chart frames, including one whose layout is a region
map.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes each case from a corpus deck under `testing/corpus/decks/first-product`
with one change (its docstring lists them). `run.sh` has PowerPoint open each deck and save a
copy (`../smartart-drawing/save_copy.applescript`) under the PowerPoint lock (`../lib/powerpoint.sh`,
which closes each deck on every way out),
and `read.py` writes what the saved copies hold into `readings.json`.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1; one run, 27 s in PowerPoint. Every
copy reads `Microsoft Macintosh PowerPoint` in `docProps/app.xml`.

| Case | What PowerPoint saved |
| --- | --- |
| `mods` | Kept every modifier list: `allowNoFillOverride allowNoLineOverride` on `cs:chartArea` and `cs:plotArea`, `ignoreCSTransforms` on `cs:lnRef`, `cs:fillRef` and `cs:fontRef`. |
| `ink` | `p:contentPart` (not `p14:contentPart`) with `p14:nvContentPartPr` and `p14:xfrm` in `mc:Choice Requires="p14"`, and an empty `mc:Fallback`, for every ink slide. |
| `treemap` | Each extended chart frame in `mc:Choice Requires="cx1"`, its empty `mc:Fallback` kept empty: a save writes no fallback picture for a frame that had none. |
| `regionmap` | The same, with the first chart's `layoutId="regionMap"` kept. |

A deck in which PowerPoint itself made the chart holds a picture of it in `mc:Fallback`: TypeSlides
1's field-corpus deck `usecases/sales-dashboard.pptx` (`Microsoft Macintosh PowerPoint`) has a `p:pic`
there for each of its extended charts.

`typeslides-model` reads the modifier lists as token lists (`cs::StyleEntryMods`,
`cs::StyleReferenceMods`, `cs::FontReferenceMods`; TypeCORE's `tools/model-gen/sdk-corrections.json`), and the
schema instance generator places a content part where the `ink` case shows it.
