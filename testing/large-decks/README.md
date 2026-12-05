# Large decks

Decks past the corpus's sizes, made at run time so none is committed: the import measurement reads
them, and the round trip and the write-back read the ones that carry pictures, video, embedded
fonts, SmartArt and OLE objects together.

```bash
python3 -I testing/large-decks/make_decks.py <out-dir>   # the decks and decks.txt
testing/large-decks/measure.sh <out-dir>                  # make, then measure natively and in wasm
```

`make_decks.py` adds slides of 600 × 600 noise pictures (about 1.08 MB each, so they do not
compress) to corpus decks, each slide on the layout of the deck's first slide. The corpus decks
keep their licences (`testing/corpus/README.md`).

| Deck | Grown from | Carries |
| --- | --- | --- |
| `grown-smartart-ole` | `tika/testPPT_various2.pptx`, 3 slides more | SmartArt, OLE objects |
| `grown-video-ole` | `shapecrawler/040_video.pptx`, 2 more | video, OLE objects |
| `grown-smartart-fonts` | `zenodo/8181282-…publishing-process.pptx`, 3 more | SmartArt, embedded fonts |
| `grown-fonts` | `shapecrawler/autoshape-case008_text-frame.pptx`, 2 more | embedded fonts |
| `pictures-10mb`, `pictures-30mb`, `pictures-100mb` | `generated/latin-bullets.pptx`, 10, 30 and 100 more | pictures |

`measure.sh` builds the `measure_import` example of `typeslides-doc` natively and for
`wasm32-wasip1`, runs the second under Node's WASI (`run_wasi.mjs`), and prints for each deck the
import (`import_pptx_deferred` in the literal form, as a viewing session opens a PPTX), the build,
the most bytes the process held above what it held before the deck (the counting allocator of
`testing/alloc-count`), and a second import of the same file, as a session imports a file that
changed. Natively the package is read from its file, as the desktop app reads it; in wasm it is
read into memory first, as the web app holds it, so the peak includes the file.

## Results

Intel Core i9-9880H (8 cores, 16 threads), 16 GB, macOS 26.6.2, Rust 1.99.1, Node 24.16.0; other
builds ran on the machine at the same time.

| Deck | MB | Native import ms | build ms | peak MB | again ms | wasm import ms | build ms | peak MB | again ms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| grown-smartart-ole | 3.49 | 353 | 285 | 12.8 | 331 | 523 | 454 | 10.4 | 231 |
| grown-video-ole | 3.53 | 199 | 141 | 8.3 | 173 | 111 | 135 | 8.0 | 127 |
| grown-smartart-fonts | 3.46 | 1101 | 1209 | 46.5 | 1238 | 565 | 983 | 28.9 | 576 |
| grown-fonts | 3.89 | 1293 | 994 | 58.8 | 1218 | 527 | 828 | 36.3 | 455 |
| pictures-10mb | 10.83 | 100 | 26 | 2.1 | 97 | 85 | 27 | 12.0 | 80 |
| pictures-30mb | 32.48 | 271 | 42 | 2.7 | 222 | 191 | 35 | 33.9 | 201 |
| pictures-100mb | 108.24 | 800 | 94 | 4.6 | 588 | 623 | 94 | 110.8 | 716 |

- The peak column counts heap bytes only, above what the process held before the deck. The whole
  process, measured by `/usr/bin/time -l` over one deck, peaked at 8.3 MB of memory footprint and
  18 MB resident for `pictures-10mb`, 13.7 MB and 26 MB for `pictures-100mb`, and 74 MB and 96 MB
  for `grown-fonts`. Natively the file is read through a file reader and never held whole; what
  the system caches of the file is not counted.
- A picture's bytes stay in the package until a slide draws it, so the build of the picture decks
  does not grow with their pictures and the native peak stays under 5 MB at 108 MB. The import
  time grows with the file: every binary part is inflated once to hash it.
- Importing again after the file changes reads and parses the whole file again, as long as the
  first import. The session then builds again only the slides whose imported files changed. Parts
  are not reused between imports: a binary part is known only by the hash of its inflated bytes,
  which reading it again recomputes, and a ZIP entry's CRC-32 and sizes do not tell two contents
  apart for certain.

The round trip of the grown decks (`decks --components --strict`): each reads back whole and
writes back the same package, and none comes back from a tier A import byte for byte (the slide
parts differ as described in `docs/design/import-restructuring.md` 「가져온 PPTX에 되쓰기」). A
narration written into each of the seven decks (`narrate`) writes only the first slide's part and
relationships, the recording, its icon, a tag part and the content types; every other entry is
copied as stored, and `testing/ooxml-validate` finds no error in the written decks.
