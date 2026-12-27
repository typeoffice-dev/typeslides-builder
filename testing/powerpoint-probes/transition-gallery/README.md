# Transition gallery probe

What PowerPoint 16.114 for macOS writes when a transition of its gallery is picked, and when a row
of 「효과 옵션」 (Effect Options) is picked after it: the element of `p:transition` and the length.

Each reading takes a slide of its own without a transition:

1. On the 「전환」 (Transitions) tab, pick the tile.
2. For a row of its options, open 「효과 옵션」 and pick the row.
3. Go on with the next slide; save the deck once all are picked.

`read.py` then reads the saved deck into `readings.json`, a line for each pick: the tile and the row
as the Korean PowerPoint names them, the element, and the length in milliseconds (`p14:dur`, or what
`spd` stands for where that is not written).

```bash
python3 -I read.py picked.tsv picked.pptx > readings.json
```

The table of `typeslides-registry` (`transition_presets.rs`) holds these readings and is compared
with them by its test.

## Findings

- A tile writes its transition with one option and one length.
- A row of the options writes a length too, whatever length was typed before. Most rows share the
  length of their tile; these have one of their own: 「검은 화면 후 다음 슬라이드」 of 「밝기 변화」 and
  「자르기」, 「십자형」, 「안으로」 and 「밖으로」 of 「도형」, the corners of 「당기기」 and 「파장」, 「가로」 of
  「블라인드」, 「확대 후 회전」 of 「확대/축소」, 「왼쪽에서」 and 「위에서」 of 「회전」 and the two bounces of
  「날기」.
- The tile the slide shows already, pressed again, changes nothing: a typed length stays.

| Tile | Its length | Typed | Then picked | Length after it |
| --- | --- | --- | --- | --- |
| 당기기 | 0.75 s | 1.50 s | 「오른쪽 위에서」 | 1.00 s |
| 밀어내기 | 1.00 s | 1.75 s | 「위에서」 | 1.00 s |
| 도형 | 0.80 s | 1.50 s | 「안으로」 | 1.20 s |
| 당기기 | 0.75 s | 1.50 s | the tile again | 1.50 s |
