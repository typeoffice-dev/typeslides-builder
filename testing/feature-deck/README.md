# Feature deck

One sectioned deck that carries the feature checks: every slide names the feature it checks in its
title and says in its look-at line what a reader compares. The deck is written in TSX under
`deck/` and built by `typeslides export`; `feature-deck.pptx` is the built deck, committed.
`OUTLINE.md` is the design and the slide list, `MIGRATION.tsv` maps each old VRT case to its slide,
and `SECTION-GUIDE.md` is the recipe for adding a section. The fixtures the slides were lifted from
are deleted; commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds them, and `compare.py` and `lift.py` read a
fixture path missing from the work tree from it (`fixtures.py`).

## Build

Run from the repository root, with the app font set (TypeCORE's `scripts/fetch-fonts.py` fetches it) and a
release `typeslides`:

```bash
cargo build -p typeslides-cli --release
export TYPECORE_FONTS=<builder checkout>/target/fonts
python3 testing/feature-deck/build.py build
```

`build` writes `feature-deck.pptx` and `slides.tsv` (section, slide key, slide number), and each
variant deck as `variants/<name>/<name>.pptx`. A variant cannot be exported on its own: `typeslides export`
reads no module outside the deck folder, so `build.py` stages it with copies of the feature deck's
`theme.ts`, `check.tsx` and `masters/`. The keys
come from the sources; the build fails when the deck's slide count or any slide's title disagrees
with them.

## Drift check

```bash
python3 testing/feature-deck/build.py check
```

`check` exports the deck into a temporary folder and exits 1 when the result differs from the
committed `feature-deck.pptx` or a committed variant `.pptx` by one byte, or when `slides.tsv` or a
variant's slide titles differ from the sources. Commit the sources, the built decks and `slides.tsv`
together.

## Comparing a slide with its fixture

```bash
python3 testing/feature-deck/compare.py testing/fixtures/underlines.pptx:2 testing/feature-deck/feature-deck.pptx:text/underlines-latin
python3 testing/feature-deck/compare.py --table testing/feature-deck/section-results/text.tsv
```

A slide lifted from a fixture moves its shapes by whole pixels and never scales them, so each
shape must draw the pixels it drew in the fixture. `compare.py` renders both decks with `typeslides render`
and counts the pixels that differ in each moved shape's region; `section-results/<section>.tsv`
holds the result of every slide. `--theme-from <deck.pptx>` renders the fixture with that deck's
theme in place of its own, for a fixture whose theme is the one difference. The PowerPoint
comparison is the VRT's.

## Against PowerPoint

The deck and each variant are cases of the VRT's PowerPoint mode (`testing/vrt/cases.tsv`), with
PowerPoint's renders under `testing/vrt/powerpoint/feature-deck/` and one tolerance per slide key
in `testing/vrt/powerpoint-slides.tsv`; `slides.tsv` (and `variants/<name>/slides.tsv`) maps the
keys to slide numbers. A rebuilt deck whose bytes change makes its references stale: render them
again as `testing/vrt/README.md` says. `vrt-findings.md` holds what the comparison found. The VRT's
svg mode draws the same decks through `typecore-svg` beside `typecore-raster`, each slide held
to its counts in `testing/vrt/svg.tsv`; a slide whose drawing changes is measured again with
`--against svg --record`.

```bash
cargo run --release --manifest-path testing/vrt/Cargo.toml -- --against powerpoint \
  feature-deck feature-deck-kinsoku-standard feature-deck-no-default-text-style
```

## Checking the migration map

```bash
python3 testing/feature-deck/migration_check.py
```

exits 1 when a `MIGRATION.tsv` move row names fewer or more targets than the fixture slides it
lists, a target is no deck slide, variant deck or path, a fixture slide is compared on none of its
targets in `section-results`, a kept target is missing, a row is written twice, or a deck slide is
named by no row and is not new coverage in `OUTLINE.md`.

## Checking paths

```bash
python3 testing/feature-deck/path_check.py [FILE ...]
```

prints every repository path named in the tracked source, scripts and Markdown (or in the files
given) that resolves to no file or folder, and exits 1 when it prints one. A path resolves in the
work tree, or in a commit the same file names by its full SHA; the script's docstring gives the
rules, and `path_check.allow` the made-up paths tests feed the code they test.

## Lifting a fixture slide

```bash
python3 testing/feature-deck/lift.py testing/fixtures/right-margin.pptx 1 --dx 0 --dy 116
```

prints the slide's elements as JSX moved by the given pixels, with frames, preset geometry, solid
fills and lines written as convenience props. A chart (`Chart`, or `ExtendedChart` inside `AlternateContent`)
takes its frame and name from its graphic frame and keeps its chart space `spPr` as written.
