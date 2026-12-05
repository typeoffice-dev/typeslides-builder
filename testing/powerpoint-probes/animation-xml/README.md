# Animation XML probe

Reads the timing XML PowerPoint for macOS writes for its colour, text format and text unit
effects, which the playback VRT decks (`testing/vrt/playback/make_deck.py --colours`, `--units`)
are written after.

```bash
python3 -I make_base.py <work-dir>/base.pptx 29
./run.sh <work-dir>/base.pptx <work-dir>/effects.pptx
python3 -I extract.py <work-dir>/effects.pptx [<slide number>...]
```

`<work-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
`make_base.py` writes one slide per effect, each with a filled and outlined shape holding two
paragraphs in Latin, Hangul, kana and Han. `run.sh` holds the PowerPoint lock while
`add_effects.applescript` adds one effect to each slide through PowerPoint's `add effect`,
converting the text unit ones with `convert to text unit effect` as the animation pane does, and
saves the deck. `extract.py` prints each slide's `p:timing`.

## Results

PowerPoint 16.114 (build 16.114.26101123).

| Effect (presetID) | What PowerPoint writes |
| --- | --- |
| 채우기 색 (1) | `p:animClr clrSpc="rgb" dir="cw"` of `fillcolor` to `a:schemeClr accent2`, 2000 ms; `p:set` of `fill.type` to `solid` and of `fill.on` to `true` |
| 글꼴 색 (3) | `p:animClr clrSpc="rgb"` of `style.color`, `p:cBhvr override="childStyle"` |
| 선 색 (7) | `p:animClr clrSpc="rgb"` of `stroke.color`; `p:set` of `stroke.on` to `true` |
| 보색 (21), 보색 2 (22), 대비 색 (23) | three `p:animClr clrSpc="hsl" dir="cw"` (`style.color`, `fillcolor`, `stroke.color`) by `p:hsl h="7200000"`, `h="-7200000"`, `h="10842353"`; `p:set` of `fill.type` to `solid`; 500 ms |
| 어둡게 (24), 밝게 (30), 채도 낮추기 (25) | the same three `p:animClr` by `s="-12549" l="-25098"`, `s="12549" l="25098"`, `s="-70588"` |
| 굵게 깜박이기 (10) | `p:anim calcmode="discrete"` of `style.fontWeight`: `normal`, `bold` from 50 %, `normal` from 60 % |
| 굵게 표시 (15) | `p:iterate type="lt"` with `p:tmAbs val="25"`, `p:set` of `style.fontWeight` to `bold`, `dur="indefinite"` |
| 글꼴 크기 (4) | `p:anim to="1.5"` of `style.fontSize` (a factor of the text's own size) |
| 글꼴 스타일 (5) | `p:set` of `style.fontStyle`, `style.fontWeight`, `style.textDecorationUnderline` |
| 스타일 강조 (31) | `p:set` of `style.color` (`p:clrVal`), `style.fontStyle` `italic`, `style.fontWeight` `bold`, `style.textDecorationUnderline` `true` |
| 밑줄 (18), 색 물결 (20), 브러시 색 (16), 색이 바뀌며 커지기 (28) | `p:iterate type="lt"` with `p:tmPct`, `p:set` (`p:clrVal`) or `p:animClr` of `style.color` and `fillcolor`, `style.fontSize` |
| 글꼴 (19) | `p:set` of `style.fontFamily` |
| 단어별 페이드, 문자별 페이드 | `p:iterate type="wd"` or `type="lt"` with `p:tmPct val="10000"` on the effect's `p:cTn` |
| 문자별 나타내기 | `p:iterate type="lt"` with `p:tmAbs val="500"` |

The hue offsets and the saturation and lightness offsets are whole 255ths of their range:
7200000 is 85/255 of a turn, 10842353 is 128/255, and 12549, 25098 and 70588 are 32, 64 and 180
of 255.
