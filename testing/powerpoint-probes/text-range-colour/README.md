# Text range colour probe

Reads what PowerPoint for macOS paints when an effect changes the fill or the line colour of one
paragraph of a shape's text (`p:animClr` with `fillcolor` or `stroke.color` on a `p:txEl`/`p:pRg`
target), which the playback draws as `docs/design/playback.md` 「색과 서식의 변화」 states.

```bash
python3 -I make_deck.py <work-dir>/trc.pptx
../playback/run.sh <work-dir>/trc.pptx <work-dir>/trc.mp4
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
Read one frame before each change (0.3 s into its slide) and one after it (2.0 s).

## Results

PowerPoint 16.114 (build 16.114.26101123), movie export.

- `fillcolor` and `stroke.color` of paragraph 0 (slides 1 and 2): nothing changes; the box, its
  outline and both paragraphs keep their colours.
- `fillcolor` and `stroke.color` of the whole shape (slides 3 and 5): the box's fill, then its
  outline, turn yellow.
- `style.color` of paragraph 0 (slide 4): that paragraph's letters turn yellow; the other keeps its
  colour.
