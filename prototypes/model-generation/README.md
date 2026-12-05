# Model generation prototype

Measures the candidates of the open decision "model generation strategy" in
`docs/design/architecture.md` on the closure of `a:CT_TextBody`: 119 complex types, 85 simple
types, 1,297 schema rows (428 element, 212 attribute, 657 enumeration).

| Crate or file | Role |
| --- | --- |
| `runtime/` | XML reader and writer, opaque fragments, value types, binding tables |
| `derive/` | `#[derive(Ooxml)]`: the codec and binding table from per-field schema bindings |
| `xsdgen.py`, `xsd.py` | Generates the closure's types from the XSDs, `raw` or `semantic` |
| `proto-c/` | Candidate (c): generated once in semantic mode with `naming.json`, then edited by hand |
| `proto-b/` | Candidate (b): `raw.rs` regenerated from the XSDs, `semantic.rs` written over it |
| `measure/` | Corpus round trip and binding dump |
| `wasm/` | One exported round-trip function per candidate, and a baseline |
| `rows.py`, `closure.py` | The closure's schema rows and counts |

Candidate (a), a hand-written model with the same derive, produces the same artefact shape as (c);
its comparison point is how much of the same rows SlideGlance 1's hand-written model covers.

## Running

```bash
PYTHONPATH=. python3 xsdgen.py ../../testing/schemas/ecma-376 CT_TextBody raw proto-b/src/raw.rs
PYTHONPATH=. python3 rows.py ../../testing/schemas/ecma-376 CT_TextBody > results/rows.json
cargo build --release -p measure
./target/release/measure roundtrip results/roundtrip.json $(sed "s|~|$HOME|" results/corpus.txt)
./target/release/measure bindings c results/bindings-c.json
cargo build --release --target wasm32-unknown-unknown -p wasm-base -p wasm-c -p wasm-b
```

## Results

Measured 2026-10-14 on Apple silicon, rustc 1.95.0.

| Measurement | (c) | (b) |
| --- | --- | --- |
| Schema rows bound (binding join) | 1,297 / 1,297 | 1,297 / 1,297 |
| Corpus `CT_TextBody` fragments round-tripped without difference | 17,983 / 17,996 | 17,983 / 17,996 |
| Clean crate build, dev (3 alternating runs) | 1.52-1.53 s | 1.57-1.58 s |
| Clean crate build, release (3 alternating runs) | 2.69-2.71 s | 2.88-2.91 s |
| wasm32 release over a 28,158-byte baseline | +631,484 bytes | +646,328 bytes |
| Lines | 2,436 model | 2,436 raw + 369 semantic (7 of 119 types) |

- The corpus is 285 unique decks from SlideGlance 1's `testing/`, `pptx-glimpse` and `ppt-master`
  (`results/corpus.txt`), 17,996 `p:txBody`, `a:txBody`, `c:rich` and `c:txPr` elements. All 13
  failures are the same in both candidates and come from four hand-made fixtures with no
  `Application` property: 9 have children out of schema order, which the writer puts back in
  schema order, and 4 lack the required `a:fld@id`. No fragment from a PowerPoint-written deck
  differs.
- Removing one field from (c) is reported by the binding join as exactly that row unbound, while
  the corpus round trip stays unchanged, because the opaque slot carries the attribute through.
- SlideGlance 1's coverage tool, run over (c)'s sources with its drawn table emptied, ticks none of
  the 210 attribute rows as read or written and none of the 428 element rows as read
  (`results/scan-vs-join.json`).
- SlideGlance 1's hand-written model, over the same rows: elements read 386 and written 206 of 428
  (40 undetermined), attributes read and written 176 of 210; it has no enumeration rows.
