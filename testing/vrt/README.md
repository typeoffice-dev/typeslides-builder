# testing/vrt

The renderer's pixel checks. A rendering rule is settled against what PowerPoint draws: the
PowerPoint mode draws each case with `typecore-raster` beside PowerPoint's own render of the
slide and compares the two pixel by pixel (below, 「Against PowerPoint」). A case PowerPoint gives
no render of is pinned to the renderer's own committed render (「Against the snapshots」), and the
`typecore-svg` backend is checked against `typecore-raster` on the same display lists
(「typecore-svg against typecore-raster」).

```bash
cargo run --manifest-path testing/vrt/Cargo.toml -- --against powerpoint [--out <dir>] [--diff] [--pdf] [<case>...]
cargo run --manifest-path testing/vrt/Cargo.toml -- --against snapshot [--out <dir>] [--record] [<case>...]
cargo run --manifest-path testing/vrt/Cargo.toml -- --against svg [--out <dir>] [--record] [<case>...]
cargo run --manifest-path testing/vrt/Cargo.toml -- --against print [--out <dir>] [--record] [<deck folder>...]
cargo run --manifest-path testing/vrt/Cargo.toml -- --against playback [--out <dir>] [--record] [<case>...]
cargo test --manifest-path testing/vrt/Cargo.toml
```

Standalone, like `testing/reference`: it needs `pdftocairo`, `rsvg-convert` (librsvg) and
`python3` on the `PATH` (the versions the counts were measured with: `scripts/vrt-tools.sh`, below), the app font set in `$TYPECORE_FONTS` (or `target/fonts`), and is not
part of the workspace's tests. Each mode prints one line per slide, writes a report into its output
folder, exits 1 when a slide fails, and 2 when a case cannot be run. A font folder that is missing or
reads no face stops the run with exit 2 and the first file that did not read, before the system font
folders are scanned or anything is written.

## The rasterizers

The references and `svg.tsv` hold counts measured with `pdftocairo` 26.08.0 (poppler) and
`rsvg-convert` 2.62.4 (librsvg 2.62.4 on cairo 1.18.6); another version moves them, and the modes
that read them stop on a version other than the one recorded. `scripts/vrt-tools.sh` installs
`rsvg-convert` as a prebuilt conda-forge package with `micromamba` into `$TYPESLIDES_TOOLS` (default
`~/.local/opt/typeslides-tools`), so nothing is compiled (Homebrew's librsvg builds LLVM from source on a
machine with no bottle for it). `pdftocairo` 26.08.0 is installed outside that folder (conda-forge
carries no poppler 26.08.0) and must be the one the `PATH` resolves with the folder's `bin` first;
`scripts/vrt-tools.sh --check` tells whether both are the pinned versions. Run the modes with its
`bin` first on the `PATH`:

```bash
scripts/vrt-tools.sh
PATH="$HOME/.local/opt/typeslides-tools/bin:$PATH" cargo run --release --manifest-path testing/vrt/Cargo.toml -- --against svg
```

## Against PowerPoint

Each `powerpoint` case of `cases.tsv` is drawn by `typecore-raster` at the document's size (96 dpi), laid
over white, and compared with PowerPoint's render of the same slide. The mode needs PowerPoint
for macOS installed (its fonts and the build the references are checked against), `pdftocairo`
and `python3`, and writes to `target/vrt-powerpoint` unless `--out` names a folder. A pixel differs when any
channel differs; the report also counts the strong pixels, where a channel differs by more than
64 levels. It writes `<dir>/<case>/slide-N.raster.png`, with `--diff` a difference image
`slide-N.diff.png` (PowerPoint's render faded, a pixel differing by up to 64 levels orange, by
more red), with `--pdf` the slide through `typecore-pdf` as `slide-N.pdf` for reading its text
and shapes beside PowerPoint's PDF, and `<dir>/report-powerpoint.tsv`. It exits 1 when a slide
differs in more pixels or more strong pixels than its case allows, its reference is stale or one
of its faces is missing (「The faces」), 2 when a case cannot be run.

### The faces

Text is drawn in the faces PowerPoint drew it in. PowerPoint embeds a subset of every face it
draws with in the PDF it saves; `pdffonts` lists them by PostScript name, and its output is kept
beside the renders as `fonts.txt`. Each name is looked up by the PostScript name its file's
`name` table records in the folders `$TYPESLIDES_POWERPOINT_FONT_DIRS` names (separated by `:`), by
default PowerPoint's own bundle (`/Applications/Microsoft PowerPoint.app/Contents/Resources/DFonts`),
`~/Library/Fonts`, `/Library/Fonts`, `/System/Library/Fonts` and its `Supplemental` folder, the
first folder holding a name winning, and within a folder the face of the highest font revision
(`head.fontRevision`), the one PowerPoint draws with: `~/Library/Fonts` holding
`NotoSansCJKkr-Regular` as version 1.004 and inside `NotoSansCJK.ttc` as version 2.004,
PowerPoint set its lines by 2.004's metrics (`testing/powerpoint-probes/ppt-findings`,
`line-metrics`). The files found are handed to
`typecore_font::deck_resolver` as the deck's own faces, so the renderer reaches them through
the product's chain (the named faces, the substitution table into the app font set in
`$TYPECORE_FONTS`, the glyph links measured for PowerPoint for Mac, the last-resort faces). The
report names the files each case drew with and the PostScript names no folder holds. A face counts
as present only when the system has also registered it (on macOS the names `atsutil fonts -list`
prints; PowerPoint's own bundle is activated by PowerPoint and needs no registration): a file copied
into `~/Library/Fonts` without being installed stays unregistered, and PowerPoint then draws with
other faces. A slide whose reference names a face that is missing or unregistered fails as `FACES`
whatever its counts, since the renderer would reach the substitution chain instead and could stay
within tolerance while PowerPoint's face is gone.

### The references

`powerpoint/` holds PowerPoint's renders, one folder per deck at its path under `testing/`
without `.pptx`, as `testing/reference render --repo-root testing` lays them out: `slide-N.png`
for every slide the deck shows, `reference.json` (the deck's SHA-256, the pages, the hidden
slides) and `fonts.txt`. `powerpoint/report.json` is the render run's report: PowerPoint's build,
macOS, the commit, the rasterizer and its version. `powerpoint/noise.tsv` is the difference
between the references and a second session's renders of the same decks, slide by slide; the
report prints it beside each slide, and a tolerance never sits below it. `deck.pdf`, the PDF the
pages were drawn from, is left out of the repository (`.gitignore`); `fonts.txt` keeps what the
comparison reads of it.

A reference is stale when the PowerPoint build or the `pdftocairo` version installed differs
from the one `report.json` records, which stops the run, or when its deck's SHA-256 differs from
the one `reference.json` records, which fails that case's slides as `STALE`. To regenerate all of
them, and the noise from a second session:

```bash
awk -F'\t' '$4 == "powerpoint" { print $2 }' testing/vrt/cases.tsv | sort -u > target/vrt-decks.txt
cargo run --manifest-path testing/reference/Cargo.toml -- render $(cat target/vrt-decks.txt) \
  --out testing/vrt/powerpoint --repo-root testing
cargo run --manifest-path testing/reference/Cargo.toml -- render $(cat target/vrt-decks.txt) \
  --out target/vrt-session2 --repo-root testing
for f in $(find testing/vrt/powerpoint -name deck.pdf); do pdffonts "$f" > "$(dirname "$f")/fonts.txt"; done
cargo run --manifest-path testing/vrt/Cargo.toml -- --noise-from target/vrt-session2
```

`testing/reference render` exports each deck twice in one session and adopts it only when the
two rasters are byte-identical, so within a session the noise is zero by construction; the
second session measures it across sessions. `--noise-from` measures the decks the second session
holds and replaces their lines of `noise.tsv`, keeping the other decks' lines.

To regenerate the references of some decks only (a deck that changed, a deck added), render them
into a scratch folder, so the full run's `report.json` stays, and copy their folders in; the
PowerPoint build and the `pdftocairo` version must be the ones `report.json` records:

```bash
cargo run --manifest-path testing/reference/Cargo.toml -- render <deck>... \
  --out target/vrt-session1 --repo-root testing
cargo run --manifest-path testing/reference/Cargo.toml -- render <deck>... \
  --out target/vrt-session2 --repo-root testing
cp -R target/vrt-session1/<deck folder> testing/vrt/powerpoint/<deck folder>   # each deck
for f in $(find testing/vrt/powerpoint/<deck folder> -name deck.pdf); do pdffonts "$f" > "$(dirname "$f")/fonts.txt"; done
cargo run --manifest-path testing/vrt/Cargo.toml -- --noise-from target/vrt-session2
```

### Tolerances

`powerpoint.tsv` holds one line per case of `cases.tsv`, tab separated: the case, `compare`,
`none` or `slides`, the most differing pixels and the most strong pixels a slide of it may have,
and what the pixels are. Notes pages and handouts are compared in their own mode (「Notes pages
and handouts」).

A `slides` case writes `-` for both counts and holds each slide to its own line of
`powerpoint-slides.tsv`: the case, the slide key, the most differing pixels, the most strong
pixels, and what the pixels are. The keys are those of the deck's slide list, `slides.tsv` in the
deck's folder (a header `section	key	slide`, then one line per slide), so a slide that moves to
another position keeps its tolerance. Every slide the list names needs a line and every line a
slide the list names; the run stops otherwise. The feature deck and its variant decks
(`testing/feature-deck`) are `slides` cases; `testing/feature-deck/vrt-findings.md` says how their
counts were measured and what the larger ones are.

A tolerance is the count measured on the slide, never below its noise.

## Notes pages and handouts

`--against print` compares every page PowerPoint printed under `powerpoint-print/` (or the deck
folders named) with ours. It needs recorded prints and refuses to run without `print.tsv`. The
references are `testing/reference print --repo-root testing`'s output, one folder per deck at its
path under `testing/` without `.pptx` and one folder per output below it (`notes`, `handouts-N`):
`page-N.png`, `reference.json` and `fonts.txt`. Each page is drawn in the faces PowerPoint printed
with, found as for the slides (「The faces」):

- a notes page is drawn by `typecore-raster` onto the paper PowerPoint printed on, scaled,
  keeping its proportions, into the paper less 18 pt on every edge and centred
  (`print::NOTES_MARGIN_PT`);
- a handout is written by `typecore-pdf` on the same paper and rasterized by the same
  `pdftocairo -r 96` as the reference, so both sheets go through one rasterizer.

`print.tsv` holds one line per page: the deck, the output, the page, the most differing and the
most strong pixels, and what the pixels are. `--record` measures the pages run and writes their
counts, keeping the reason of every page it already knows and writing an empty reason for a new
page, which the next check refuses until a person fills it. The mode writes
`<dir>/<deck folder>/<output>/page-N.raster.png` (notes) or `handout.pdf` and `page-N.png`
(handouts), a `page-N.diff.png` beside each, and `<dir>/report-print.tsv` (default
`target/vrt-print`); it exits 1 when a page is over its counts or its deck changed since the print
(`STALE`).

## Against PowerPoint's movie

A `playback` case is a deck PowerPoint saved as a movie and the frames `testing/reference playback`
kept of it under `cases/<case>/playback/` (`docs/design/playback.md`, 「기준 렌더와 재생 VRT」):
`movie.json` and one PNG a frame, `s<slide>-k<step>-t<ms>.png` for a click step and
`s<slide>-tr-t<ms>.png` for the transition into a slide. The movie itself (`movie.mp4`) is left out
of the repository (`cases/.gitignore`); `movie.json` records its SHA-256 and every reading.

Each frame is drawn by `typeslides-playback` at its position, from the slide at rest that
`typeslides-render` draws, through `typecore-raster` at the movie's size (1920 x 1080 for a
16:9 deck), laid over white and compared with the frame. A pixel differs when a channel differs by
more than 5 levels, the movie's compression error on still frames, and is strong past 64. A frame
taken while something moves is drawn at its time and half a frame (16 ms) before and after it, and
the closest drawing counts: the time of a change is read from the movie to a frame.

`playback.tsv` holds one line per frame: the case, the frame file, the most differing and the most
strong pixels, and what the pixels are. `--record` measures the frames and writes their counts,
keeping the reason of every frame it already knows and writing an empty reason for a new one,
which the next check refuses until a person fills it. The mode writes
`<dir>/<case>/<frame>.raster.png`, a `.diff.png` where it differs, and `<dir>/report-playback.tsv`
(default `target/vrt-playback`); it exits 1 when a frame is over its counts or its reference is
stale (`STALE`): the deck's SHA-256, the PowerPoint build or the ffmpeg version differs from the one
`movie.json` records.

The case's deck is written by `playback/make_deck.py` with the plan the reference tool reads
(`deck.json`: each slide's background, the length of each click step and of the transition into
it): `playback-authoring` with no option, `playback-filters` with `--filters`, `playback-builds`
(effects on paragraphs) with `--builds`, `playback-copies` (paragraphs of shapes with a shadow or a
reflection) with `--copies` and `playback-transitions` (blinds, checker, zoom, cover
and pull between slides of boxes) with `--measures`, `playback-cuts` (a cut, a cut through black and
a slide that comes in by its layout's transition) with `--cuts`, `playback-moves` (motion paths one
after the other on one shape, and exits by movement and size after a path, an entrance and a growth)
with `--moves`, `playback-exits` (PowerPoint's own exits by movement, turn and size) with `--exits` and
the effects PowerPoint adds to that deck by `testing/powerpoint-probes/effects/exits.applescript`,
`playback-morph` (morph transitions
by object, word and letter between pairs of slides) with `--morph`, `playback-morph-pictures` (the
same with pictures) with `--morph-pictures`, `playback-morph-kinds` (names on elements of one kind and
of different kinds, lines, texts, crops, shadows and glows) by
`testing/powerpoint-probes/morph-content/kinds.py`, `playback-morph-parts` (texts, mirrored shapes and
groups, and what lies under an outline that changes) by `parts.py` there, `playback-timings` (click steps started at the
times a slide's TIMING tag records; each slide's `length_ms` is its `advTm`) with `--timings`, and the slide-show cases with `--show` (a trigger clicked after
the last step) and `--triggers` (a trigger clicked again while it plays, and a trigger and the main
step playing together). To make a case's references again, with
PowerPoint under the lock, and never with `--movie` naming the output folder's own movie, which the
tool copies onto itself:

```bash
python3 -I testing/vrt/playback/make_deck.py testing/vrt/cases/playback-authoring/deck.pptx
cargo run --manifest-path testing/reference/Cargo.toml -- playback \
  testing/vrt/cases/playback-authoring/deck.pptx --plan testing/vrt/cases/playback-authoring/deck.json \
  --out testing/vrt/cases/playback-authoring/playback --repo-root .
cargo run --manifest-path testing/vrt/Cargo.toml -- --against playback --record playback-authoring
```

A case played as a slide show has `show.json` and `show-<n>.png` from
`testing/reference slideshow` instead of a movie: each picture is lossless, named with its slide and
the time it was captured, and the case is stale when its deck or the PowerPoint build differs. Its
position is the show plan's (`ShowPlan`): the show's inputs (the right arrow, a press on a shape)
are replayed through it to the picture's time, so the case compares the rules that take inputs as
well as the drawing. The picture shows some moment between asking for the capture and getting it
back (`window_ms`), and that window is searched in steps of 33 ms for the closest drawing. The
boxes a picture names as `chrome` (the show's control bar, which `testing/reference slideshow`
finds in the slide's empty lower left corner) are left out of its comparison; every other pixel is
compared. A movie export never plays a trigger sequence, so this is how a trigger is compared.
To make its references again, with PowerPoint under the lock (it is brought
to the front for the burst):

```bash
python3 -I testing/vrt/playback/make_deck.py testing/vrt/cases/playback-show/deck.pptx --show
cargo run --manifest-path testing/reference/Cargo.toml -- slideshow \
  testing/vrt/cases/playback-show/deck.pptx --plan testing/vrt/cases/playback-show/deck.json \
  --out testing/vrt/cases/playback-show/playback --repo-root .
cargo run --manifest-path testing/vrt/Cargo.toml -- --against playback --record playback-show
```

## Against the snapshots

A `snapshot` case is drawn by `typecore-raster` onto white and compared with
`snapshots/<case>/slide-N.png`, the render of it committed when the case was recorded. The pin is
the renderer's own earlier output, a regression pin and not an oracle: a change it reports shows
that what the renderer draws changed, and is examined, then recorded again with `--record` when
intended. A slide passes when every pixel equals its pin's. The slide is drawn in no face of its
own, through the product's chain from the app font set on, so the pins hold for that font set. The
mode writes `<dir>/<case>/slide-N.raster.png`, `slide-N.diff.png` where a pixel differs, and
`<dir>/report-snapshot.tsv` (default `target/vrt-snapshot`).

## typecore-svg against typecore-raster

Each slide of a `powerpoint` case, and each page of the notes of a slide that has notes
(`render_notes_text`), is drawn once into a display list, in the faces PowerPoint drew the deck with
(the references' `fonts.txt`). The list is written by `typecore-svg` (text as glyph outlines) and
rasterized by `rsvg-convert` onto white, and drawn by `typecore-raster` onto white, and the two
renders are compared. Two rasterizers anti-alias every edge apart (`rsvg-convert` draws with cairo,
`typecore-raster` with vello_cpu), so each page is held to the differing and strong pixels
measured on it, in `svg.tsv`: a header naming the `rsvg-convert` the counts were measured with, then
the case, the key (the slide key, with `#notes-<page>` for a notes page), the differing and the
strong pixels, and the reason the two renders differ that much. Another `rsvg-convert` stops the
run, and so does a line with an empty reason (exit 2, before any page is drawn); every page needs a
line and every line of a case run a page. `--record` measures the cases run and writes their counts,
keeps the reason of every page it already knows, and writes an empty reason for a new page, which
the next check refuses until a person fills it. The mode writes `<dir>/<case>/slide-N.svg`,
`slide-N.svg.png`, `slide-N.raster.png`, the same for `notes-<slide>-<page>`, a `.diff.png` where
they differ, and `<dir>/report-svg.tsv` (default `target/vrt-svg`).

Where a slide differs in many strong pixels, the cause is one of these, each checked against
`rsvg-convert` with a document of its own:

- pattern fills: `rsvg-convert` draws a tile at its user-space size and resamples it, so a crisp
  one-unit cell is blurred across two pixels; the raster backend draws the tile at the device
  scale with crisp cells kept on whole pixels (`fills/patterns`);
- `feMorphology`: `rsvg-convert` draws a radius past 10 px as 10 px; the raster backend erodes by
  the radius stated (`effects/soft-edges-shapes`, `effects/soft-edges-mixed`);
- `feComponentTransfer` with a slope of 255 (an alpha threshold): `rsvg-convert` draws nothing
  where the result is opaque by the specification's formula (`pictures/alpha-effects`);
- a small picture drawn tenfold: the two resample its pixels with different filters
  (`effects/source-pixel`).

## Cases

`cases.tsv` lists the feature deck with its variant decks (`testing/feature-deck`, status
`powerpoint`), the playback deck (status `playback`) and the decks PowerPoint stops at an
embedded-content dialog on (status `snapshot`):
its deck, the slides it selects (empty for every slide), its status and what it covers. The two
`snapshot` decks, `testing/fixtures/content-parts.pptx` and `testing/fixtures/embedded-objects.pptx`,
are SlideGlance 1's (`SlideGlance/slideglance`, MIT, commit
`9acafe0eddbe0f685670cd6805883fc65807b45a`), saved from editors by its contributors.

## Leads from Jev

`jev-triage.py` takes a run's output folder and asks Jev (TypeSafe's decision model, through
`jev-decide`) about each page that left its tolerance, or the pages `--keys` names:

```bash
python3 testing/vrt/jev-triage.py --mode powerpoint|svg|snapshot|playback [--out <dir>] [--moved] [--keys <key>...] [--since <rev>]
```

Each request carries the reference and our render, the region differing most cropped from both,
the row's counts and recorded reason, and the rendering commits since the row's tolerance last
changed (or since `--since`), at most 30. It asks what kind of difference dominates, which commit
explains it and whether the recorded reason still describes it. An answer under `--floor` (0.82)
is asked again with more evidence: each commit's full message and files, the difference image,
the crops at their own size and the slide's TSX source. Requests, answers and `leads.tsv` go to
`<dir>/jev/`. It needs Pillow, git and `jev-decide` with a TypeSafe key in `~/.zshenv`, and is not
part of CI.

In the playback mode a page is a frame of PowerPoint's movie of a `playback` case beside our drawing
of the same position (`<dir>/<case>/<frame>.raster.png`), its key is the frame's file name, and it
reads `<dir>/report-playback.tsv` and the reasons of `playback.tsv`. The request adds what the frame's
name says (the slide, the step or the transition into it, the time) and the deck's description of
the slide, offers a timing difference as a kind (the effect caught further along or behind the
movie's moment), and the second, richer request adds the script that writes the deck. Its tests are
`python3 -m unittest discover -s testing/vrt -p 'test_*.py'`.

An answer is a lead for the next step, not a verdict: a page is settled by reverting the named
commit and rerendering, or by measuring against PowerPoint.
