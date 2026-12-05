# MicroType Express check

Decodes every MicroType Express compressed face embedded in the decks it is given and counts the
faces that fail. A part counts when it is a `ppt/fonts/*.fntdata` Embedded OpenType container
whose flags set `TTCOMPRESSED`; it is decoded through
`typecore_font::embedded::embedded_face_bytes` and the result parsed with `ttf_parser`.

## Running

From this directory:

```bash
cargo run --release -- <deck.pptx>...
```

- One line per compressed part: `ok <part> glyphs=<n>` or `FAIL <part>: <error>`. With `--chars`
  before the decks, each `ok` line also gives the number of characters the face maps and those
  outside printable ASCII (`mapped=<n> beyond=<characters>`).
- The last line is `decoded N, failed M`.
- The exit status is 0 only when every part decoded and every deck could be read.

## The decks

The decks this is run on are your own documents, usually saved by PowerPoint for Windows, which
compresses the faces it embeds. They stay where they are: the tool reads them in place and writes
nothing, not the decks, not the decoded faces. Report the counts, never the decks or their faces,
and never copy a deck or a face into this repository.
