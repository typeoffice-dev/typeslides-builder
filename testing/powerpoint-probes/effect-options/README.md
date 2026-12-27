# Effect options probe

Measures what PowerPoint 16.114 for macOS writes for the options of an effect (repeats, reversal,
rewinding, acceleration, speed), for text builds, emphases and motion paths, and where the start
group after each of them begins.

```bash
python3 -I probe.py <container>          # writes effect-options-base.pptx, options.pptx, options.log
python3 -I probe.py --list               # the cases in slide order
python3 -I ../animation-xml/extract.py <container>/options.pptx [<slide number>...]
```

`<container>` is a folder inside PowerPoint's container
(`~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<name>`). The probe
takes the PowerPoint lock itself. Each slide holds one case: its effect on a shape of three
paragraphs (levels 0, 1 and 0, seven words, thirty letters without spaces) with a fill, then a fade
of a second shape that starts after the previous effect. The delay of that fade's group is the end
PowerPoint takes for the case.

## The options on the effect's time node

| Option | Attribute of the effect's `p:cTn` | Delay of the group after it |
| --- | --- | --- |
| none, 0.5 s | `fill="hold"` | 500 |
| reversal | `autoRev="1"` | 1000 |
| 2 repeats | `repeatCount="2000"` | 1000 |
| 3 repeats and reversal | `repeatCount="3000" autoRev="1"` | 3000 |
| 0 repeats | `repeatCount="0"` | 500 |
| repeats until the end of the slide | `repeatCount="indefinite"` | 500 |
| repeats until the next click | `repeatCount="indefinite"` and an `endCondLst` with `onNext` | 500 |
| repeats for 2.5 s | `repeatDur="2500"` | 500 |
| rewinding | `fill="remove"` | 500 |
| rewinding and 2 repeats | `repeatCount="2000" fill="remove"` | 1000 |
| acceleration 0.3, deceleration 0.4 | `accel="30000" decel="40000"` | 500 |
| smooth start, smooth end | `accel="50000"`, `decel="50000"` | 500 |
| speed 2, speed 0.5 | `spd="200000"`, `spd="50000"` | 500 |
| speed 2 and 2 repeats | `repeatCount="2000" spd="200000"` | 1000 |
| 2 s | `dur="2000"` on the behaviours | 2000 |
| 2 s, reversal and 2 repeats | `repeatCount="2000" autoRev="1"` | 8000 |
| restarting | `restart="always"`, `"whenNotActive"`, `"never"` | 500 |

The two repeats without an end were chosen in the animation pane. The end PowerPoint takes is the
length of a pass, doubled by a reversal and multiplied by the repeats. It counts neither the speed
nor the length stated for the repeats, takes 0 repeats and repeats without an end as one pass, and
takes an effect whose pass has no end (`dur="indefinite"`) as 0.

## Text builds

- By word and by letter: `<p:iterate type="wd"><p:tmPct val="10000"/></p:iterate>` (`lt` for
  letters) before the behaviours, one build entry for the shape. The group after it starts at the
  length of a pass and the steps between the units, 10% of the pass each: 800 for the seven words
  and 1950 for the thirty letters of a 0.5 s fade, 3200 for the words of a 2 s one. The breaks between
  paragraphs are not counted. Two repeats double the whole.
- By paragraphs of the first level: the background (`<p:bg/>`) starts as the build is asked to, then
  each paragraph of level 0 (`p:txEl`/`p:pRg`) is an effect of a click step of its own, and the
  deeper paragraphs after it start with it. The build entry is `build="p" animBg="1"`; all the
  effects share its `grpId`.
- By paragraphs of the second level: the paragraphs of level 1 take a click step too, and the entry
  says `bldLvl="2"`.
- By all levels: the background and every paragraph start together in one group, and the entry says
  `build="allAtOnce"`.
- By no levels: one effect of the whole shape.

## Emphases

`presetClass="emph"`, 2 s, every behaviour `fill="hold"` unless said:

| Emphasis | `presetID`, `presetSubtype` | Behaviours |
| --- | --- | --- |
| spin | 8, 0 | `p:animRot by="21600000"` of `r`; a negative angle turns back |
| grow or shrink | 6, 0 | `p:animScale` with `p:by x="150000" y="150000"`; a stated size adds `p:to` |
| transparency | 9, 0 | `p:set` of `style.opacity` to 0.5 and `p:animEffect filter="image" prLst="opacity: 0.5"` with `rctx="IE"`, both `dur="indefinite"` with no `fill` |
| fill colour | 1, 2 | `p:animClr clrSpc="rgb" dir="cw"` of `fillcolor` to `accent2`, sets of `fill.type` to `solid` and `fill.on` to `true` |
| line colour | 7, 2 | `p:animClr` of `stroke.color`, a set of `stroke.on` to `true` |
| font colour | 3, 2 | `p:animClr` of `style.color` with `override="childStyle"` |

The fill and line colours carry no build group and no build entry, and the font colour's build entry
says no `animBg`.

## Motion paths

`presetClass="path"`, 2 s, `accel="50000" decel="50000"`: `p:animMotion origin="layout"
pathEditMode="relative" ptsTypes=""` of `ppt_x` and `ppt_y`, its `path` in shares of the slide's
width and height (`M 0 0 L -0.25 0 E`; a closed path ends in `Z`). `presetID` is 35 for left, 63 right,
64 up, 42 down, 49 diagonally down to the right, 1 circle, 37 arc down, 36 turn right and 24 loop de
loop.

## What scripting refuses

A negative repeat count, the direction of a scale, a font size of 200, an effect started by a click
on a shape and another path for a motion path. `options.log` names each with PowerPoint's answer.
