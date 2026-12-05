# Tag case probe

What PowerPoint saves for tag lists whose names are not in upper case or not in name order.
`make_deck.py <deck.pptx> <out.pptx>` adds three tag lists to the first slide of a deck (one on the
slide, one on each of its first two shapes): `beta, alpha, Gamma`; `alpha, beta, delta`;
`Zeta, ALPHA, mixedCase`. Save a copy through PowerPoint (`../smartart-drawing/save_copy.applescript`)
under `lockf -k /tmp/typeoffice-powerpoint.lock` and read `ppt/tags/` of the copy.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6, one save: every name is written in upper
case and every list keeps its order (`BETA, ALPHA, GAMMA`; `ALPHA, BETA, DELTA`;
`ZETA, ALPHA, MIXEDCASE`). The registry writes tag names in upper case, an object's in the order
of the upper-case names and a list's in its own order; the importer prints a tag list as an object
only when its upper-case names are ascending (`crates/typeslides-registry/src/print/mod.rs`).
