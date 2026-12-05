# PowerPoint export cost: per deck against per slide

What one save as PDF costs in PowerPoint for a deck of 1, 10 and 40 slides, through the driver the
VRT PowerPoint mode renders its references with (`testing/reference`).

## Setup

| Item | Value |
| --- | --- |
| PowerPoint | 16.113.4 (build 16.113.26100421) |
| macOS | 26.1 |
| Builder commit | `31b830b` (worktree `int/feature-deck`) |
| Driver | `target/release/reference export <deck> <pdf>`: copy into the container job folder, open, save as PDF, close by name; one session per call |
| Lock | the whole run held `lockf -k /tmp/typeoffice-powerpoint.lock`, so the times exclude waiting for it |
| Decks | TSX decks written by a generator, exported with `typeslides export` at 13.333 x 7.5 in, N = 1, 10, 40 |
| Slide content | a title, a look-at text box, four preset shapes (solid, gradient, pattern and solid fills) holding Latin, Korean, Japanese and Chinese runs; every fourth slide a clustered bar chart with data labels, every fourth slide offset two a 4 by 3 table |
| Order | one warm-up export of the 1-slide deck, then three rounds, the deck order rotated each round |
| Date | 2026-10-16, 10:22 to 10:23 local |

Every call exited 0 with empty stderr, no dialog appeared, and every PDF has the deck's page count
(1, 10, 40).

## Measurements

Wall time of one `reference export` call, seconds.

| Deck | Warm-up | Round 1 | Round 2 | Round 3 | Mean |
| --- | --- | --- | --- | --- | --- |
| 1 slide | 6.018 | 6.004 | 7.208 | 5.464 | 6.23 (rounds 1-3) |
| 10 slides | | 6.091 | 6.278 | 5.428 | 5.93 |
| 40 slides | | 4.937 | 6.120 | 6.126 | 5.73 |

## Reading

- The fixed cost of one PowerPoint session (open, save as PDF, close) is about 6 s on this
  machine: 4.9 to 7.2 s over ten calls.
- The per-slide cost is below what these runs resolve. The 40-slide deck took no longer than the
  1-slide deck (mean 5.73 s against 6.23 s), and the spread between calls of the same deck is
  up to 1.7 s. Taking that spread as the bound, 39 extra slides cost less than about 1.7 s, so a
  slide of this content costs under 0.05 s.
- The bound holds for the content above. A slide with pictures, blurred effects or 3-D may cost
  more; stage 5 measures the finished deck itself.

## What it means for the VRT session

`testing/reference render` exports each deck twice in one session (it adopts a render only when
the two rasters are byte-identical) and the noise run renders every deck again in a second
session. `testing/vrt/cases.tsv` names 94 distinct decks; 91 of them have a PowerPoint render (3
stop at an embedded-content dialog).

Projection from the figures above, PowerPoint time only (rasterising with `pdftocairo` is per page
and is not counted):

- Now: 91 decks x 2 exports x about 6 s = about 18 minutes per reference run, twice that with the
  noise session.
- With the feature deck: 3 decks with PowerPoint renders (the feature deck and the two variant
  decks; `embedded-objects.pptx` and `content-parts.pptx` give none) x 2 exports x about 6 s =
  about 36 s, plus the feature deck's 162 slides at under 0.05 s each, under 9 s: under 1 minute
  per reference run.

This is a projection from a 1/10/40-slide measurement, not a measurement of the finished deck;
stage 5 measures the session before and after (A7).

## Measured on the built decks

Wall time of one `testing/reference render` call per deck (two exports in one PowerPoint session,
both rasterized by `pdftocairo`), PowerPoint 16.113.4, builder commit `d826808`, 2026-10-16.

| Deck | Slides | Session 1 | Session 2 | Session 3 |
| --- | --- | --- | --- | --- |
| `feature-deck.pptx` | 203 | 34.8 s | 37.2 s | 37.2 s |
| `variants/kinsoku-standard` | 1 | 18.4 s | 17.8 s | 17.5 s |
| `variants/no-default-text-style` | 1 | 15.9 s | 15.7 s | 15.2 s |
| Three decks | 205 | 69.1 s | 70.7 s | 69.9 s |

Rasterizing the feature deck's PDF once takes 9.0 to 9.4 s, so about 18 s of each feature deck
call is `pdftocairo` and about 17 to 19 s is PowerPoint's two exports.

The same call over the 94 decks `testing/vrt/cases.tsv` named before the feature deck took 1570.5 s
in one run on the same day (92 adopted, 2 stopped at the embedded-content dialog), with builds and
VRT runs sharing the machine; the three reference runs recorded on a quieter machine took 746, 807
and 986 s. The feature deck's three decks take under 71 s, and they are every deck the references hold: the
kept decks give PowerPoint no render and are pinned by the VRT snapshot mode instead.
