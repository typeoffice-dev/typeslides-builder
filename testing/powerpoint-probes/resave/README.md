# Re-save probe

PowerPoint's own save of the quarterly deck (`testing/decks/quarterly`), for the parts the deck
test compares with it beyond the effects (`../effects/expected-motion.xml`): the timing of the
slide that plays a video and an audio, and the table `DataTable` writes.

To refresh after a change to the deck, the media timing the registry writes or `DataTable`:
export the deck (`typeslides export`, or the `tsx_deck` test, which leaves `quarterly.pptx` in the cargo
target's `tmp/`), copy it into PowerPoint's container, save a copy through PowerPoint
(`../smartart-drawing/save_copy.applescript`) under `lockf -k /tmp/typeoffice-powerpoint.lock`,
and run

```bash
python3 -I extract.py <saved-copy.pptx> .
```

`extract.py` writes `expected-media.xml`, the media slide's timing with shape IDs written as the
shape's place in its tree, and `expected-table.xml`, the table without the namespace
declarations PowerPoint makes on its elements (`a16:colId`, `a16:rowId`).

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, one save. The media timing and the table
TypeSlides writes are the same as PowerPoint's save; `crates/typeslides-doc/tests/tsx_deck/main.rs`
requires them to stay so.
