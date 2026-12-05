# Animation display probe

Measures what PowerPoint for Mac draws for a slide's animations in the normal view: the order tags
on the shapes and the Animation Pane (`docs/design/viewer.md` 「보기」 애니메이션 표시).

```bash
ANIM_JOB=<job dir in PowerPoint's container> ANIM_INPUT=<compiled ink-keep/input.swift> \
  python3 -I probe.py <out dir> '[["click",383,231],["wait",1],["click",1155,284],["shot","pane"]]'
```

`make_deck.py <job>/am.pptx` writes the deck: one slide of shapes with a click, with-previous,
after-previous, exit-only and emphasis-only effect, a rotated shape, a group member, a shape at
the slide's left and top edges, a shape with two effects, a hidden shape and a 1 pt shape. The
steps are `click x y` (points of the main display, PowerPoint in front), `key`, `wait s`, `shot tag`.
The ribbon's 「애니메이션」 tab is at (383, 231) and its 「애니메이션 창」 button at (1155, 284) on this
Mac's 2048 point display with PowerPoint's window at its default place; read them from a first
`shot` when the window stands elsewhere. The probe runs under the PowerPoint lock.

## Results

PowerPoint 16.114, macOS 26.6.2. The tags show as soon as the 「애니메이션」 tab is selected; the
pane adds the list.

- A tag is a rounded box 22.5 pt wide for one digit and 17 pt high, fill `#F7F7F7`, edge `#8B8B8B`
  1 pt, corner about 2 pt, a black number of about 12 pt; its right edge stands 8 pt left of its
  shape's left edge and its top edge level with the shape's top edge, outside the slide when the
  shape touches the slide's left edge.
- A rotated shape's tag follows the rotated shape's bounding box. A group member's tag stands at
  the member. A 1 pt shape carries its tag. A shape touching the slide's top edge keeps its tag
  level with its top.
- The number is the click step: click effects count 1, 2, 3 ...; a with-previous or after-previous
  effect takes the number of the click effect before it. A hidden shape carries no tag but its
  click step is counted (the next click effect is numbered after it).
- A shape with two effects carries two tags, the second 22.5 pt under the first (a gap of 5.5 pt).
  An exit-only and an emphasis-only shape carry tags.
- The pane (title 「애니메이션」, 「모두 재생」 with move-up, move-down and remove at the right) lists
  a row per effect: the step number on every row, a cursor icon on a click effect, the class icon
  (green star for an entrance), and the first line of the shape's own text (the shape's name
  does not show where it has text).

- Step 0: effects that start with the slide (a first group with `delay="indefinite"` and the
  `onBegin` condition of the main sequence, holding an after-previous and a with-previous effect)
  carry the tag 「0」; the first click effect after them is 「1」 (`am0.pptx`, `make_deck.py <out> step0`).
- Selecting a row turns the pane's 「모두 재생」 into 「재생 시작」 (play from the selected effect),
  draws the row orange-red and the shape's tag with a red edge. A press on a row with the other
  button opens a menu of 「재생 시작」 and 「삭제」; the pane ends with the collapsed sections
  「효과 옵션」, 「타이밍」 and 「트리거」. The pane's header also holds move-up, move-down and remove
  buttons.

Every rule here is measured on the running PowerPoint.
