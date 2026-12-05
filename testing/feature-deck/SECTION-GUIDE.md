# Building a section

The recipe an agent follows to build one section of the feature deck. Sections are built in
parallel, one agent each, on disjoint files. `sections/text.tsx` and `sections/text/` are the
worked example; read them first. The fixtures the slides are lifted from are deleted once the deck
carries their checks; commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds them, and `lift.py` and `compare.py`
read a fixture path missing from the work tree from it (`fixtures.py`).

## The files a section owns

| File | What it holds |
| --- | --- |
| `deck/sections/<section>.tsx` | the section's name and its slides in order (the stub exists; fill its `slides` list) |
| `deck/sections/<section>/<slide>.tsx` | one slide per file, default export |
| `deck/media/<section>-<name>.<ext>` | the pictures the section's slides name |
| `section-results/<section>.tsv` | each slide's comparison with its fixture slide |

A section agent changes nothing else under `deck/`. `deck.tsx` already imports every section file
and leaves out a section whose `slides` list is empty, so no section edits it. A change to
`check.tsx`, `theme.ts`, a master or `deck.tsx` goes to the agent that coordinates the sections,
never into a section's commit. `feature-deck.pptx`, `slides.tsv`, `OUTLINE.md` and
`MIGRATION.tsv` are shared: see "Committing" below.

## The section file

```tsx
// Section <section>: <name>. One slide per file under sections/<section>/, listed here in deck order.
import type { DeckSection } from "../section";
import presets from "./<section>/presets";
import showcase from "./<section>/showcase";

const section: DeckSection = {
  name: "<name>",
  slides: [
    presets,
    showcase,
  ],
};

export default section;
```

Keep this shape: `build.py` reads the imports and the `slides` list with a pattern, one
`import <name> from "./<section>/<slide>";` per slide and identifiers only in the list. The order
of the list is the slide order of `OUTLINE.md`'s table for the section.

## A slide file

```tsx
// <section>/<slide>: <fixture> slide <n>, moved down by <dy> px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="<section>/<slide>"
    title="<the feature, from OUTLINE.md>"
    lookAt="<what a reader compares>"
  >
    <Shape name="..." frame={moved({ x: 571500, y: 571500, width: 1143000, height: 2095500 }, 0, 952500)} ... />
  </CheckSlide>
);
```

- The key is `<section>/<slide>`, the slide name as `OUTLINE.md` lists it. Write `id`, `title` and
  `lookAt` as plain string literals and put `CheckSlide` first in the file: `build.py` takes the
  first `id="..."` and `title="..."` of the file and checks the built deck's title against it.
- The title and look-at copy is English. The look-at line is written without its `Look at:`
  prefix; `CheckSlide` adds it.
- `CheckSlide` takes `layout` (default `check`; `check-tall` for a fixture frame taller than the
  content area; `light-check` and `dark-check` for `masters/*`),
  `textColor` for a slide whose background is dark, and any `Slide` prop (`background`,
  `transition`, ...).
- Content goes in the content area: x 0.5 to 12.833 in, y 1.6 to 7.2 in (`CONTENT` in
  `check.tsx`; at 96 dpi x 48 to 1232 px, y 154 to 691 px). It may run to the slide's edge where a
  fixture's frame is larger than its drawing, never into the title or the look-at line.
- On layout `check-tall` the title and the look-at line share one band at the top and the content
  area runs from y 56 px (`CONTENT_TALL`) to the slide bottom: a frame taller than 537 px keeps its
  size there.
- Content is moved, never scaled. Content too large for one slide is split into two slides,
  `<slide>` and `<slide>-2`, both in `OUTLINE.md` and `MIGRATION.tsv`.
- Two kinds of content are drawn on a grid counted from the slide's origin, so they draw the same
  pixels only when moved by a whole number of grid periods:
  - a chart (`Chart`, `ExtendedChart`) moves by multiples of 8 px: gridlines, tick marks and bar
    edges stand on a 1/300 in grid of the slide (`crates/typeslides-render/src/chart/snap.rs`,
    PowerPoint's measured behaviour), 3.125 cells to the pixel, so 8 px (25 cells) is the
    smallest move that keeps every position; `chart-effects/style-1` moved by 114 to 132 px drew
    10098 to 10814 pixels differently, by 120 and 128 px none;
  - a pattern fill moves by multiples of 32 px: its 8 pt tiles are laid against the slide
    (`crates/typecore-render/src/fill/pattern.rs`), and three tiles, 24 pt, are the first
    whole number of pixels, 32; `fills/patterns` moved by 73 px differed in 102718 pixels, by
    80 px in 67219, by 96 px in none.
- A slide with no fixture slide (new coverage) writes its content with the convenience components
  directly.

## Lifting a fixture slide

1. Print the fixture slide's elements, moved into the content area:

   ```bash
   python3 testing/feature-deck/lift.py <fixture.pptx> <n> --dx <px> --dy <px>
   ```

   The move is in whole pixels (a pixel is 9525 EMU); `moved()` refuses anything else. Choose
   `--dy` so the topmost lifted frame starts at y 154 px or below. The output lists the slide's
   background, its notes and the media the import copied as comments.
2. Paste the elements under `CheckSlide`. Drop the fixture's own title box where the deck title
   says the same. Elements may take different moves to rearrange them; give each element its own
   `moved(..., dx, dy)`.
3. Copy each picture the slide names into `deck/media/<section>-<name>` and change the path in the
   element.
4. A slide jump (`rId: "slide:<key>"`) names a key of this deck.
5. Leave what `lift.py` left raw (`txBody`, effect lists, custom geometry, chart parts) as it is.

`typeslides import` writes `testing/fixtures/equations.pptx` with one fraction whose missing denominator it
pads and reports, and writes a chart's user shapes drawing, chart style and colours as the
`CdrDrawing`, `ChartStyle` and `ColorStyle` children of `Chart`. A defect of the import is reported
to the coordinator, never worked around in a slide; `crates/` and `apps/` are not a section's to
change.

## Build, render, compare

```bash
export TYPECORE_FONTS=<builder checkout>/target/fonts
python3 testing/feature-deck/build.py build
target/release/typeslides render testing/feature-deck/feature-deck.pptx --out <scratch>/render --format png
python3 testing/feature-deck/compare.py <fixture.pptx>:<n> testing/feature-deck/feature-deck.pptx:<key> [--pick I,J] [--old-pick I,J]
```

Look at every slide's render. Then record each comparison in `section-results/<section>.tsv`:
one row per fixture slide a deck slide takes shapes from, with the header

```
key	old	pick	old_pick	moves	paired	dropped	added	compared_px	differing_px	above_1_px	max_delta	result
```

Fill `key`, `old` (`<fixture.pptx>:<n>`, or `-` for new coverage), `pick` and `old_pick` (or `-`),
write `-` in the output columns, and run

```bash
python3 testing/feature-deck/compare.py --table testing/feature-deck/section-results/<section>.tsv
```

which fills the output columns. A fixture saved with another theme (the editor-saved fixtures'
2007 colour scheme, the writer decks' thinner theme line widths) is compared under the deck's
theme: the table takes a `theme_from` column before `result`, and a row naming
`testing/feature-deck/feature-deck.pptx` there runs with `--theme-from`, which renders a copy of
the fixture with the deck's theme in place of its own. Use it only where the theme is the one
difference, and say in `result` what the fixture's own theme changes. Write `result` by hand: `pass: no pixel differs by more than 1`
when `above_1_px` is 0, otherwise why the slide differs, found by looking at the difference (an
inherited text style, a dropped background, a renderer defect). A difference is never left
unexplained. A difference of one channel level on edge pixels is the rasterizer's coverage
rounding and is a pass. Check that `paired` counts every lifted shape and that `moves` names no
`not-whole-pixels`; a size the fixture repeats pairs in order, which `--old-pick` corrects.

`compare.py` checks the lift, not the rendering: PowerPoint is compared in stage 3.

## Committing

Several agents commit to one branch, so a section commit names its own paths:

```bash
git checkout -- Cargo.lock testing/reference/Cargo.lock
git add testing/feature-deck/deck/sections/<section>.tsx testing/feature-deck/deck/sections/<section> \
        testing/feature-deck/deck/media/<section>-* testing/feature-deck/section-results/<section>.tsv
git commit -F <message file> -- <the same paths>
```

Do not commit `feature-deck.pptx` or `slides.tsv` in a section commit: they change with every
section, and two agents committing them collide. The coordinator rebuilds them once after the
sections land, runs `build.py check` and commits them. `OUTLINE.md` and `MIGRATION.tsv` changes (a
split slide, a changed title, a target moved) go in the section's report, not its commit; the
coordinator applies them.

Building in the worktree adds `[[patch.unused]]` blocks to `Cargo.lock` and
`testing/reference/Cargo.lock`; restore both before every commit and never commit them. The
message is a conventional commit in English, ends with its last sentence and has no
`Co-Authored-By` or `Claude-Session` line and no em dash; the `commit-msg` hook refuses both, and
`--no-verify` is not the answer.
