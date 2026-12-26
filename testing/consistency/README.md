# Consistency

Hashes every pipeline stage's output for the decks in `decks.txt`, so that one machine's run can be
compared with another's: the package read and written back, a deck folder's sources transformed,
evaluated, built and written, and every deck's slides drawn as display lists, SVG documents, the
raster backend's premultiplied RGBA at scale 1 and one PDF. `src/lib.rs` names each stage.

## Running

```bash
python3 ../typecore/scripts/fetch-fonts.py --dest target/fonts  # once: the pinned app font set, from a TypeCORE checkout beside this one
export TYPECORE_FONTS=$PWD/target/fonts
cd testing/consistency
cargo run --release --bin consistency -- decks.txt hashes.json
python3 compare.py recorded/macos-arm64.json hashes.json
```

Run it from a checkout outside the parent folder of the sibling repositories, or the parent's
`.cargo/config.toml` patches the builder's crates to the sibling checkout. Without
`$TYPECORE_FONTS` no text is drawn and every render stage differs; `render-fonts` says which
case a run was. A `$TYPECORE_FONTS` folder that is missing or reads no face stops the run at
startup (exit 2) with the first file that did not read. The wasm build is `wasm-pack build wasm --release --target nodejs --out-dir
../target/wasm-pkg` and `node run-wasm.mjs target/wasm-pkg decks.txt hashes-wasm.json` (run from this folder, whose
`.cargo/config.toml` builds the module with simd128 as the web viewer is built), which reads
the same font files through `$TYPECORE_FONTS`; a folder that reads no face stops it with exit 2 and the same
message as the native run. `TYPESLIDES_WASM_PKG=target/wasm-pkg node --test tests/wasm-fonts.mjs` pins that.

`compare.py` lists every deck and stage whose hash differs between the files it is given and exits
1 when there is one. The `consistency` workflow runs macOS, Windows, Linux and wasm and compares
them with the recorded file.

## The slide show

A deck with timing or a transition adds three stages (`src/playback.rs`): `playback-display-list`
(the display lists of the show's pictures, their `Debug` form), `playback-raster` (the raster
backend's premultiplied RGBA at scale 1) and `playback-next-change` (what the playback answers a
viewer asking when to draw next). Each is one hash over the positions in order, each position's
label hashed before its picture. The positions follow from the deck: every step of every slide at
its start, its middle and the time it settles at (a step that plays until something ends it is
sampled over one second), and the change into every slide with a transition, its own, its layout's
or its master's (the first slide has none to draw) at the start, the quarters and the end of the
transition. Time is an input of the playback and nothing reads a clock, so every platform gives the
same hashes (`docs/design/playback.md`, 「시간은 입력이다」). `decks.txt` holds the playback VRT decks
`playback-authoring`, `playback-filters`, `playback-builds`, `playback-transitions` and
`playback-morph` (`testing/vrt/cases/<name>/deck.pptx`), which carry every authored effect,
build, transition and morph the playback draws.

## Recorded hashes

`recorded/macos-arm64.json` is a release build with Rust 1.99.1 and the fetched app font set, made
at the commit that last changed it; macOS on Apple silicon and on Intel x86_64 give the same hashes.

A change to the pipeline's output states each deck and stage whose hash it moves, and the file is
recorded anew from a native and a wasm run of the changes together. A hash that differs from the file
and that no change states is a fault, and so is a stated move that does not show.

A recorded hash moves only when what a stage produces moves, never with the workspace version.
`render-pdf` is the one stage whose output names the version: the PDF's `/Producer` string. Its
hash is therefore taken over the PDF without that string's value and without the
cross-reference table and the `startxref` offset, which are byte positions of the objects and so
follow from the rest of the file (`src/pdf.rs`). Every object stays in the hash: pages, fonts,
images, the outline, the catalog and the info dictionary's other entries. A release that moves
only the version leaves the file as recorded; the PDF the product writes keeps its producer.

The recorded playback stages of `playback-authoring` draw the split transition's mask as one
rectangle under one gradient mirrored about the centre line, not as two halves with a gradient
each: the same alpha sampled over twice the span, so its pixels are within one level of the two
halves.

Every stage is the same on every build. The renderer computes every sine, cosine, tangent,
arctangent, exponential, logarithm, power, cube root and hypotenuse on an output path with the
`libm` crate, never with std's float methods, which call the platform's math library (macOS's
natively, Rust's own `libm` in wasm32) and differ in the last bits; `clippy.toml` refuses those
methods in the workspace. kurbo, which curves, arcs, rotations and stroke outlines go through, is
patched in from TypeCORE's `vendor/kurbo` to do the same, and so is ttf-parser's transform. This tool's
manifest patches kurbo, emf-core and ttf-parser as the builder workspace does, so it hashes what
the product draws. A native release build, a native debug build and the wasm build give the hashes
`recorded/macos-arm64.json` holds.

SVG pictures go through `usvg`, whose `rotate` and `skewX`/`skewY` transforms take std's
trigonometry; no deck of `decks.txt` holds one, so this run does not cover them.
