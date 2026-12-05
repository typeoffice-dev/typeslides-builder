# On-screen readings, PowerPoint 16.114

Each reading below was taken with PowerPoint held in the foreground (synthetic clicks through
cliclick, keys through System Events key codes) on 2026-10-18, with the person's consent and under
`/tmp/typeoffice-powerpoint.lock` for each burst. The input source was ABC (U.S. layout) throughout
and was never changed. The raw output is `readings.jsonl` (one JSON line per reading,
`"foreground": true`); the captures named below sit beside it.

## Steps

```
./run.sh <shot-dir>              # every reading
./run.sh <shot-dir> 2 4          # only readings 2 and 4
./run.sh <shot-dir> --dry        # opens, reads and closes each deck without activating PowerPoint
```

`run.sh` writes the decks (`make_decks.py`, one per reading) into the job folder
`~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/screen-read` and runs
`drive.py` under the lock. For each deck `drive.py`:

1. opens it, checks that PowerPoint lists no dialog other than the deck's own window, and sets the
   view to zoom to fit;
2. brings PowerPoint to the front (`activate`, then System Events `visible` and `frontmost`, since a
   PowerPoint launched with `open -g -j` stays invisible after `activate` alone);
3. captures the document window (`screencapture -l`, window id from `ppt-windows.swift`), finds the
   two magenta markers every slide carries and maps slide inches to screen points from them
   (83.0 screen points per inch in these runs);
4. clicks, drags and types as the reading says, reading the selection after each step through
   AppleScript (`selection type`, `shape range` name, `has child shape range`, `child shape range`
   name, and the selection's `text range` `offset` and `text length`);
5. closes the deck without saving. At the end it hides PowerPoint.

Text offsets are PowerPoint's: 1-based, so a caret before the first character reads offset 1 and a
caret after character n reads n + 1.

`ppt-windows.swift` prints window id, bounds and name; `testing/powerpoint-probes/screen-windows.swift`
is kept as it is because several scripts read its two-column output.

## 1. Backspace after a committed Hangul syllable

Deck `sr-backspace`: a text box holding the committed text 「한글」 (written into the deck).
Click on the text, Right arrow four times, Backspace (key code 51) once.

- Caret before Backspace: offset 3, length 0 (after 「글」).
- Text after: 「한」; caret offset 2.

Backspace removes the whole committed syllable 「글」, not its last jamo. Capture:
`backspace-after.png`.

## 2. End on a wrapped line

Deck `sr-end-key`: a 3 in text box, 28 pt, paragraph 「alpha beta gamma delta epsilon zeta」.
PowerPoint lays it out as three lines: 「alpha beta 」「gamma delta 」「epsilon zeta」, so line 1
is 11 characters ending in the space.

- Click in the first word: caret offset 1.
- End (key code 119): caret offset 12, length 0, which is after the trailing space of line 1
  (the same index at which line 2 starts).
- The caret is drawn at the end of line 1, one space width right of 「beta」, not at the start of
  line 2. Capture: `end-key-caret.png` (one of six captures a quarter second apart; the caret blinks).

## 3. Caret and composition underline at a line break

Unverified. The current input source is ABC, not a Korean input method (HIToolbox
`AppleSelectedInputSources`), and the input source is not changed on a machine somebody uses.

## 4. Clicks among overlapping shapes

Deck `sr-overlap`, in z order bottom to top: `Filled` (solid fill, 1 pt line, x 2-6 in, y 1.5-4.5 in),
`NoFill` (no fill, 3 pt line, x 4-8 in, y 2.5-5.5 in), `TextOnly` (text box with no fill and no
line, x 5-10 in, y 3.5-6 in, text 「Text only」 at 28 pt). Before every click: a click on bare slide
and Escape, so each click starts from no selection. Offsets are in screen points at 83.0 points
per inch.

| Point | Selection after one click |
| --- | --- |
| inside Filled only | Filled |
| inside Filled, under NoFill's empty interior | Filled |
| NoFill's empty interior, nothing below | nothing |
| on a TextOnly glyph, above Filled and NoFill | TextOnly, text edit, caret offset 3 |
| TextOnly empty area, above Filled and NoFill | TextOnly, as a shape |
| TextOnly empty area, above NoFill's interior | TextOnly, as a shape |
| TextOnly empty area, nothing below | TextOnly, as a shape |
| on NoFill's right edge line | NoFill |
| NoFill's right edge +3, +6, +8 pt outside | NoFill |
| NoFill's right edge +10, +12, +16, +24 pt outside | nothing |
| NoFill's right edge -4, -8 pt inside | NoFill |
| NoFill's right edge -12, -16 pt inside | nothing |
| Filled's left edge -3, -6 pt outside | Filled |
| Filled's left edge -8, -10, -12, -16, -24 pt outside | nothing |

So: the empty interior of a no-fill shape is not a hit and lets the click through to the shape
below; a text box with no fill and no line is hit anywhere inside its frame, entering text edit only
on a glyph. A click near a line hits it within a band around the edge's centre line: for the
3 pt line (1.7 screen points half width) the last hit is 8 points out and the first miss 10 points
out, the last hit 8 points in and the first miss 12 points in; for the 1 pt line the last hit is
6 points out and the first miss 8 points out.

## 5. Adjust handle dragged past its range

Deck `sr-adjust`: roundRect `Rounded`, 4 x 3 in, `adj` 16667 (read as 0.16667 through
`adjustment_value`). Click to select, then drag the yellow handle along the top edge.

- Dragged from its place to x 9.5 in (past the end of its range): `adj` 50000 (0.5).
- Dragged from there to x 1.0 in (past the start): `adj` 0.
- The shape's left, top, width and height did not change, so the drags held the handle.

PowerPoint clamps the value to the range [0, 50000] while dragging.

## 6. Rotation handle of a flipV shape

Deck `sr-flipv`: isosceles triangle `Flipped`, 4 x 3 in, `flipV="1"` (apex at the bottom).
Selected with one click. The rotation handle stands below the bottom edge of the box, the flipped
side, beside the yellow adjust handle at the apex; nothing stands above the top edge. Capture:
`flipv-selected.png`.

## 7. First click on a group

Deck `sr-group`: group `Grp` of `Member1` and `Member2`. Clicks on `Member1`'s centre, 0.6 s apart
beyond the 0.8 s settle after each click, so they are two single clicks.

- First click: the group is selected (`shape range` Grp, `has child shape range` false).
- Second click: the member is selected inside the group (`shape range` Grp, `has child shape range`
  true, `child shape range` Member1).
