# Ink keep probe

Settles the form PowerPoint for Mac keeps a slide show's ink in when the show ends and the keep
prompt is answered 「예」, and whether it opens the ink TypeSlides keeps in that form
(`docs/design/viewer.md` 「잉크 저장」; `typeslides_doc::slide_ink_edit`,
`typeslides_pptx::set_slide_ink`, `typecore_model::ink::write_inkml`).

```bash
./run.sh <job-dir> <out-dir>
```

`<job-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
`make_deck.py` writes two slides over `latin-bullets.pptx`'s masters, each with a title line. Under
the PowerPoint lock, `drive.py` starts the show, turns the pen on (⌘P), draws a V and a horizontal
line (`input.swift` posts the pointer), picks the highlighter from the show's menu (포인터 옵션 ›
형광펜) and draws over the title, presses Escape twice, takes a picture of the prompt, presses
「예」, saves the deck as `ink-probe-saved.pptx`, reopens it and saves it as PDF. `reopen.py` opens
`typeslides-written.pptx`, the same strokes kept by the `keep_ink` example of `typeslides-doc`, records
its windows and saves it as PDF. The menu rows and the prompt's buttons are pressed at their places
on this Mac's 2048 by 1280 point display; accessibility lists no button of the prompt.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.2.

- Ending a show that drew ink asks 「잉크 주석을 유지하시겠습니까?」 with 「아니요(D)」 and 「예(K)」,
  「예」 the default button. A show with no ink ends without asking.
- 「예」 keeps each slide's ink as content parts at the end of the shape tree:
  `mc:AlternateContent` › `mc:Choice Requires="p14"` › `p:contentPart p14:bwMode="auto" r:id`,
  named 「잉크 n」, with a `p14:xfrm`, and an `mc:Fallback` picture (`p:pic`, a PNG under
  `ppt/media/`, its frame 9360 EMU larger on each side). The highlighter's strokes are one part and
  the pen's another after it.
- Each part is related by the custom XML relationship to `ppt/ink/inkN.xml`, content type
  `application/inkml+xml` by an override.
- The InkML's `X` and `Y` are integers in centimetres at a resolution of 1000 per centimetre, in
  the slide's own space: the V's first point is `7056 7056`, 2540160 EMU, the frame's offset. The
  pen's format has an `F` channel of 0 to 32767, written 24575 for a mouse; the highlighter's has
  none. Points after the first are written as first and second differences.
- The pen's brush is `width` and `height` 0.05292 cm and `color` `#FF0000` (the show's red); the
  highlighter's is `width` 0.08819 cm, `height` 0.35278 cm, `color` `#FFFF00`, `tip` `rectangle`
  and `rasterOp` `maskPen`, with no `transparency`.
- `p14:xfrm` is the box around the part's points; the horizontal highlighter stroke's is
  `off 1905120 1524240`, `ext 5207400 360`: an axis the points do not spread along is one InkML
  unit.
- The saved deck reopens with no dialog.
- `typeslides-written.pptx` (no fallback picture, the namespaces declared on the inserted elements) opens
  with no dialog and no repaired copy. Its PDF and TypeSlides's render of it draw the V and the
  highlighter band in the same place and width: within the strokes' 850 by 200 px box at 96 dpi,
  6041 ink pixels in PowerPoint's and 6046 in TypeSlides's, 802 differing by more than 40 levels,
  all along the stroke edges.

Every rule here is read from these files.
