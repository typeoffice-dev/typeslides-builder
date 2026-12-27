# PowerPoint open check

Opens every written package in PowerPoint for macOS and records whether PowerPoint opened it as
written or stopped to repair it (`docs/design/coverage.md`, 「PowerPoint 열기 검사」). Each deck goes
through the single-deck probe in `testing/powerpoint-probes/open`.

```bash
testing/powerpoint-open/run.sh <decks.txt> <report.json> [--root <dir>] [--batch <n>]
python3 testing/powerpoint-open/report.py status <report.json>
testing/powerpoint-open/prove.sh <clean.pptx> <proof.json>
```

- `run.sh` opens each deck listed in `decks.txt` (one path per line) and writes the report.
  Paths under `--root` are recorded relative to it.
- `report.py status` prints `current`, or `stale: <reason>` and exits 1.
- `prove.sh` shows that the check separates a package built to need repair from a clean one
  (below).

## How it drives PowerPoint

- PowerPoint is sandboxed, so each deck is copied into a job folder under
  `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/` and opened from there;
  the folder is removed afterwards.
- Decks are opened in batches of `--batch` (10 by default). Each batch runs under the machine-wide
  lock `$TYPESLIDES_POWERPOINT_LOCK` (`/tmp/typeoffice-powerpoint.lock` by default), taken through
  `../powerpoint-probes/lib/powerpoint.sh`, so two runs never drive PowerPoint at once and none
  holds it for long. The probe, started under that hold, does not take the lock again.
- The probe finds the deck it opened by name among the open presentations, never as the active
  presentation, and closes only that one, without saving. A deck that times out is closed by name.
  PowerPoint is never quit, and a presentation someone else has open is never read or closed.
- The probe looks for a dialog every two seconds while the open runs, so the repair prompt is seen
  in about 4 s rather than after the 40 s AppleEvent timeout. Clearing it then watches for the
  untitled windows PowerPoint shows after the prompt until none has appeared for 10 s, so a deck
  that stops at the prompt costs about 40 s in all (39 s measured for one such deck).

## Results

| Result | Meaning |
| --- | --- |
| `ok` | PowerPoint opened the deck; `detail` lists each slide's shape types as PowerPoint reports them |
| `REPAIR` | PowerPoint stopped at a dialog, such as its repair prompt; `detail` has its text |
| `TIMEOUT` | PowerPoint did not answer within 60 s; the deck was closed by name |
| `ERROR` | the probe failed otherwise, or found a dialog already up before the open (`BLOCKED`); `detail` has what it printed |
| `EXPECTED_REPAIR` | `REPAIR` on a deck PowerPoint asks to repair as it is; `expected_repair` has the reason |

The corpus data marks the decks PowerPoint asks to repair before TypeSlides writes them:
`testing/corpus/sources.json` gives each source's such decks under `powerpoint_repairs`, with the
reason. `report.py write` counts a repair of one of them, or of the package the round trip wrote for
it (named by the deck's path with each `/` as `__`), as `EXPECTED_REPAIR` and records the reason on
every deck so marked; one that opened without asking stays `ok` and is printed as a warning, since
the mark no longer holds for that PowerPoint. `report.py expected <deck>...` prints the reason for
each named deck so marked, and `testing/reference` classifies its comparisons by it.

PowerPoint repairs some defects without asking, so `ok` shows that PowerPoint reads the deck, and
schema validity is `testing/ooxml-validate`'s to judge.

## Detection

`prove.sh` writes defective copies of a clean deck with `make-broken.py`, opens them and the clean
deck, and compares each result with the one expected:

| Package | Defect | Expected |
| --- | --- | --- |
| `duplicate-slide-id.pptx` | the presentation's second `p:sldId` takes the first one's `id` | `REPAIR` |
| `missing-part.pptx` | the first slide's layout relationship targets a part the package lacks | `REPAIR` |
| `duplicate-shape-id.pptx` | the first slide's last shape takes the `id` of the shape before it | `ok` |
| `clean.pptx` | none | `ok` |

On PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, with
`testing/corpus/decks/generated/latin-bullets.pptx` as the clean deck, three runs of `prove.sh` gave
the expected result for all four packages. Both repair prompts were drawn inside a document window.

On PowerPoint 16.114 (build 16.114.26101123) the repair prompt is reported three ways from one run to
the next: as a dialog without text, as no window at all while it stands on screen, and late, after
the open has already failed because the repaired deck opens under another name. The probe therefore
also reads PowerPoint's on-screen windows (`testing/powerpoint-probes/screen-windows.swift`, built
into `target/probes`), takes a dialog without text as the prompt only once it has stood for 20 s,
since a long deck's document window reads the same way while it opens, and after a failed open waits
up to 15 s for the prompt, taking a dialog with text at once and one without text only once it has
stood for 5 s in a row, since accessibility also loses PowerPoint's windows for a moment while a
deck opens. A prompt accessibility does not list is cancelled with Escape. A deck that does not open
cleanly keeps its job folder, closed by name, until a later run finds its run ended. `prove.sh` with
`latin-bullets.pptx` gave the expected result for all four packages and left no PowerPoint window on
screen, and the corpus run gave 123 decks ok and the one expected repair.
A duplicate shape id on a slide does not make PowerPoint prompt (two runs on `latin-bullets.pptx`),
and neither did a shape taking the shape tree's own id `1` or a table row one cell short (one run
each on `latin-table.pptx`); the duplicate shape id is kept as an `ok` case so a PowerPoint that
starts prompting for it shows up as a mismatch. A duplicate relationship id in
`presentation.xml.rels` prompted as well (one run).

## Report

`report.json` in this folder is the committed result for the round trip's `--out` packages of
`testing/corpus/decks` and `testing/consistency/decks`, the decks `typeslides-doc`'s tests
export from `testing/decks/quarterly` and the node deck (`quarterly.pptx`, `node-deck.pptx`),
`typeslides export` of `testing/decks/deck-files` (`deck-files.pptx`: smart tags and theme variants, which
no corpus deck holds), and the feature deck and its variant decks as `testing/feature-deck/build.py`
exports them (the committed `.pptx` files, once `build.py check` has found them equal to a fresh
export).
`testing/reference` writes its reports in the same format.

| Key | Value |
| --- | --- |
| `tool` | `powerpoint-open`; `powerpoint-render` and `powerpoint-compare` for `testing/reference` |
| `powerpoint` | `version` and `build` from PowerPoint's `Info.plist` |
| `macos` | `version` and `build` from `sw_vers` |
| `commit` | `git rev-parse HEAD` when the report was written |
| `dirty` | whether the work tree had changes under `inputs` then |
| `inputs` | the paths the decks are made from |
| `generated_at` | UTC time the report was written |
| `counts` | decks per result |
| `decks` | `path`, `sha256` of the deck file, `result`, `detail` |

A report is stale when its decks were made from a dirty work tree, or when any of `inputs` changed
between its `commit` and `HEAD`. The design's rule reads "a report whose commit is not `HEAD`";
taken literally, the commit that adds the report would make it stale, so only changes to the
inputs count.

To regenerate it:

```bash
find testing/corpus/decks testing/consistency/decks -name '*.pptx' | LC_ALL=C sort > target/decks.txt
mkdir -p target/roundtrip-out
cargo run --release --manifest-path testing/roundtrip/Cargo.toml --bin typeslides-roundtrip -- \
  target/decks.txt target/roundtrip-report.json --out target/roundtrip-out
cargo nextest run -p typeslides-doc tsx_deck:: node_deck::   # writes target/tmp/{quarterly,node-deck}.pptx
python3 testing/feature-deck/build.py check   # needs a release typeslides and TYPECORE_FONTS
mkdir -p target/authored && cp target/tmp/quarterly.pptx target/tmp/node-deck.pptx \
  testing/feature-deck/feature-deck.pptx testing/feature-deck/variants/*/*.pptx target/authored/
TYPECORE_FONTS=$PWD/target/fonts cargo run -p typeslides-cli --bin typeslides -- export testing/decks/deck-files target/authored/deck-files.pptx --saved-at 2026-01-01T00:00:00Z
ls -d $PWD/target/roundtrip-out/*.pptx $PWD/target/authored/*.pptx > target/open-decks.txt
testing/powerpoint-open/run.sh target/open-decks.txt testing/powerpoint-open/report.json --root $PWD/target
```

## Tests

```bash
python3 -m unittest discover -s testing/powerpoint-open
```

`test_report.py` covers the stale rule and the counting of expected repairs.
