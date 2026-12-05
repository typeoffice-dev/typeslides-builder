# Flip and shape locks

Which `a:spLocks` attribute takes Flip Horizontal and Flip Vertical away in PowerPoint, and what
a flip does to a selection that mixes a locked shape with an unlocked one. Read on PowerPoint
16.114 (build 16.114.26101123), Korean interface, with PowerPoint hidden.

## Running

    python3 -I make_deck.py
    ./read.sh
    ./read_mixed.sh

`make_deck.py` writes `target/probes/flip-locks/flip-locks.pptx` over the notes fixture's master:
slides 1 to 12 hold one right triangle named `Locked`, slide 1 unlocked and each later slide with
one `spLocks` attribute alone; slides 13 to 15 hold `Locked` and `Plain`, as a `noRot` shape
beside a plain one, two plain shapes and two `noRot` shapes. `read.sh` selects the shape of
slides 1 to 12 by AppleScript and reads the enabled state of 정렬 › 회전 또는 대칭 through System
Events; `read_mixed.sh` selects both shapes of slides 13 to 15, reads the same items, presses
수평 뒤집기 through accessibility when it is enabled and reads each shape's `horizontal flip`.
Each script takes its own hold of the PowerPoint lock (`../lib/powerpoint.sh`), opens the deck,
closes it by name without saving, and on every way out closes what is left of it and watches
until no window of it remains. With no presentation open every item reads disabled, so the reading tells
the states apart.

## Readings

| Selection | 수평 뒤집기 · 수직 뒤집기 | After 수평 뒤집기 |
| --- | --- | --- |
| unlocked shape | enabled | |
| `noRot` | disabled (the 90 degree turns too) | |
| `noSelect` | the shape cannot be selected | |
| `noGrp`, `noChangeAspect`, `noMove`, `noResize`, `noEditPoints`, `noAdjustHandles`, `noChangeArrowheads`, `noChangeShapeType`, `noTextEdit` | enabled | |
| `noRot` shape and a plain shape | enabled | both flipped, the `noRot` one included |
| two plain shapes | enabled | both flipped |
| two `noRot` shapes | disabled | neither flipped |

`noRot` is the one lock that takes flipping away, and only while every selected shape carries
it.
