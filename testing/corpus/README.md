# Deck corpus

Real presentations that reading, writing and rendering are measured against.

| Folder | Source | Licence |
| --- | --- | --- |
| `decks/libreoffice` | LibreOffice core, `sd/qa/unit/data/pptx` | MPL-2.0 |
| `decks/poi` | Apache POI, `test-data/slideshow`: presentations and the other package kinds (show, template, macro-enabled) | Apache-2.0 |
| `decks/open-xml-sdk` | Open XML SDK presentation test assets | MIT |
| `decks/python-pptx` | python-pptx, `tests/test_files` | MIT |
| `decks/generated` | written by `make-decks.py` from Wikipedia excerpts | CC-BY-SA-4.0 |
| `decks/first-product` | SlideGlance 1's probe generator: Office 2016 charts, ink content parts, Office Math | MIT |
| `decks/shapecrawler` | ShapeCrawler, `ShapeCrawler.Tests/Assets` | MIT |
| `decks/tika` | Apache Tika, the PPTX files of the Microsoft parser module's `test-documents` | Apache-2.0 |
| `decks/zenodo` | Zenodo10K decks under CC0 or CC-BY | per deck, see `sources.json` |
| `decks/powerpoint` | synthetic decks saved unchanged by PowerPoint 16.114, so their bytes are PowerPoint's own | MIT |
| `refused` | password-protected packages from ShapeCrawler and Tika | MIT, Apache-2.0 |

`sources.json` records each source's repository, commit and licence, and under
`powerpoint_repairs` the decks PowerPoint asks to repair as they are, with the reason; such a deck
stays in the corpus for the round trip, and `testing/powerpoint-open` counts its repair as expected.
A deck from ShapeCrawler, Tika or Zenodo10K is in the corpus when its SHA-256 is new and it carries an
element, attribute, enumerated attribute value, relationship type or content type that no earlier deck
carries; a space in an upstream file name is a hyphen here, and a deck over 2 MB is left out. The
password-protected packages in `refused` are compound files, not ZIP packages: no check reads them, and
`crates/typeslides-pptx/tests/encrypted.rs` pins that reading refuses each as encrypted.
`decks/index.json` lists the scripts each deck carries. A deck whose licence cannot be established
is not committed. The attribution text is in the repository's `NOTICE`.

## Checks that read it

- `testing/roundtrip` reads every deck, writes it back and compares the two packages part by part;
  every deck must come back identical. It also counts the opaque fragments each deck's typed parts
  keep, by namespace; with `--rows` it fails on a fragment that is a child row of the coverage table
  (an element the schemas declare in the type that keeps it).
- `testing/ooxml-validate --written` checks that writing added no schema error the original lacks.
- `crates/typeslides-pptx/tests/stack.rs` reads and writes every deck on the 1 MB stack the wasm
  build runs on.

```bash
find testing/corpus/decks testing/consistency/decks \( -name '*.pptx' -o -name '*.pptm' -o -name '*.ppsx' \
  -o -name '*.ppsm' -o -name '*.potx' -o -name '*.potm' \) | LC_ALL=C sort > target/decks.txt
cargo run --release --manifest-path testing/roundtrip/Cargo.toml --bin typeslides-roundtrip -- \
  target/decks.txt target/roundtrip-report.json --out target/roundtrip-out --rows testing/coverage/rows.json
```

## Regenerating the generated decks

```bash
python3 testing/corpus/make-decks.py
```
