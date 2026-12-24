# Shape editing probe

Settles, without bringing PowerPoint to the front, two answers of the builder's shape editing
(`typeslides-model` `geometry::points`, `typeslides-render` `boxes::shape_edit`):

- whether PowerPoint opens a custom geometry written as an edited path is written
  (`EditPath::to_custom_geometry`) and keeps it as written;
- what a crop does to a picture's frame and `a:srcRect`, read through PowerPoint's AppleScript
  crop properties.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> [deck...]
```

`make_decks.py` writes the decks over `testing/fixtures/vector-metafile.pptx`'s masters (read from
commit f2cc0b84) and `manifest.json`; `run.sh` has PowerPoint save a copy of each deck, one deck per
hold of the PowerPoint lock, and `read.py` writes `readings.json`. `crop.applescript` reads and sets
the crop before it saves.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6, 2026-10-19.

### A written custom geometry

Every case opened and was saved with the same geometry once parsed (2026-10-19, 8 s): the empty
`a:avLst` and `a:ahLst`, a guide pair `csX<i>` / `csY<i>` (`*/ x w W`, `*/ y h H`, negative
coordinates included) and a connection site at angle 0 for every point a command ends on,
`a:rect l="l" t="t" r="r" b="b"`, and each path's size, fill and commands, point for point.

| Case | Geometry |
| --- | --- |
| `ellipse-edited` | an ellipse's four quarter cubics, its top vertex moved up with its handles |
| `rect-curved` | a rectangle whose top segment is a curve with a handle above the box |
| `open-line` | an open path with `fill="none"`: a line and a curve |
| `hole` | an outer square and an inner square drawn the other way, in one path |
| `outside-box` | a triangle with vertices left of and below its box (negative coordinates) |
| `path-size` | a path written against 1000 by 500 in a 2000000 by 1000000 EMU box |

### A crop

A 200 by 100 pt picture at (100, 100) pt:

| `a:srcRect` written | crop PowerPoint reports (left, top, right, bottom) |
| --- | --- |
| `l="25000" r="25000"` | 50, 0, 50, 0 |
| `l="-25000" r="-25000"` | -50, 0, -50, 0 |

| Set | Frame after (left, top, width, height) | `a:srcRect` saved |
| --- | --- | --- |
| crop left 20 pt | 120, 100, 180, 100 | `l="10000"` |
| crop left -20 pt | 80, 100, 220, 100 | `l="-10000"` |

A crop moves the frame's edge and leaves the picture where it was drawn: 20 pt off a picture drawn
200 pt wide is 10 % of it, and the frame's left edge moves in by those 20 pt. A negative crop pads
the picture, written as a negative `a:srcRect` value. The points PowerPoint's crop properties
report are in the picture's original size, not the fraction of the drawn picture: the first
row's 25 % of a picture drawn 400 pt wide reads as 50.

## On-screen readings

PowerPoint 16.114 has no scripting for merging shapes, editing points or drawing a freeform, so
these readings drive it on screen, with the person's consent for the foreground (2026-10-19) and
under the PowerPoint lock for each burst:

```bash
python3 -I ../lib/powerpoint.py tool mouse.swift <tools>/mouse
swiftc -O -o <tools>/ax ax.swift
swiftc -O -o <tools>/ppt-windows ../screen-readings/ppt-windows.swift
python3 -I make_screen_decks.py <job>/fg
python3 -I drive.py <job>/fg <shots> <tools> merge points kinds kinds2 crop warp freeform
```

`drive.py` opens a deck, brings PowerPoint to the front, maps slide inches to screen points from
the two magenta markers on every slide, clicks and drags through `mouse` and presses ribbon
controls through `ax` (the accessibility API), saves a copy where the reading changed the deck,
closes the deck and hides PowerPoint. It takes the PowerPoint lock for the whole burst and
closes every deck it opened on every way out (`../lib/powerpoint.py`). `extract_saved.py` writes each saved copy's shapes into
`saved/`; `readings-screen.jsonl` holds what each burst printed.

### Merge (`saved/merge.xml`)

The rectangle (2, 2)-(5, 4.5) in, selected first, and the ellipse (4, 3)-(7, 5.5) in, each pair
merged from 도형 서식 › 도형 병합 (통합, 결합, 조각, 교차, 빼기):

- Every result is a custom geometry named 「자유형 N」 filled as the first shape. Its frame is the
  box bounding its curves: the union stands at (1828800, 1828800), 4572000 by 3200400 EMU; the
  intersection at (3657600, 2809632), 914400 by 1305168, its top where the ellipse crosses the
  rectangle's right edge.
- Each path is written against the frame's size in EMU, whole numbers. The ellipse's curves stay
  cubic Béziers, cut where the outlines cross; PowerPoint's own crossing points stand a few hundred
  EMU off the exact ones, joined by short line segments.
- The geometry carries a guide pair `csX<i>` / `csY<i>` (`*/ x w W`, `*/ y h H`) and a
  connection site at angle 0 for every point a command ends on, and the text rectangle
  `l t r b`.
- Union, intersect and subtract (the first shape less the second) give one shape; combine gives
  one shape of two contours (the parts one shape covers); fragment gives three shapes, stacked
  from the bottom: the part both cover, the first shape's own part, the second's.

### Point editing (`saved/points.xml`, vertex kinds in `readings-screen.jsonl`)

Entered from 도형 서식 › 도형 편집 › 점 편집; the kind a vertex shows is the one its context menu
checks (부드러운 점, 직선 점, 꼭지 점).

- An ellipse shows four smooth vertices at the middles of its sides; a rectangle's and a rounded
  rectangle's vertices are corners, the rounded rectangle's at both ends of each corner arc.
- Dragging a rounded rectangle's vertex up 0.49 in wrote its corner arcs as one cubic each, the
  handles at 0.5523 of the radius (the four-thirds tangent rule), the dragged vertex's handle moved
  with it, and the straight top edge beside it as a cubic whose handles stand a third of the way
  along, the one at the vertex moved with it. Dragging a rectangle's corner left every edge
  straight.
- After a drag the frame is the box bounding the curves, and the path is rewritten against it with
  the same guide pairs and connection sites as a merge; a custom geometry keeps a path size of its
  own (a 300 by 200 path came back 10592 by 12442).
- Custom geometry kinds: handles on one line at different lengths read as 직선 점 and at equal
  lengths as 부드러운 점, both inside the box bounding the vertices; a vertex on that box read as
  꼭지 점 whatever its handles (equal or different lengths on one line), and so did one whose
  handles stand at a right angle.

What the rows, the keys and the presses did to a 4 by 3 in rectangle at (3, 2) in
(`draw_cases.py drive … points`):

- A vertex selected shows a handle on each side; on a straight edge it stands a third of the way
  along. A straight edge dragged at its middle became a curve before the new vertex, its handles a
  third of the way along and the one at the vertex moved with it, and stayed straight after it.
- The menu of a vertex: 점 추가, 점 삭제, 경로 열기, 경로 닫기, 부드러운 점, 직선 점, 꼭지 점 (its own
  kind checked), 점 편집 끝내기. The menu of a segment: 점 추가, 세그먼트 삭제, 경로 열기, 경로 닫기,
  직선 세그먼트, 곡선 세그먼트 (its own kind dimmed), 점 편집 끝내기. 경로 닫기 is dimmed on a closed
  path; 경로 열기 and 세그먼트 삭제 are dimmed on an open one.
- 점 추가 on a vertex added one right after it, where the press was, and left the vertex selected.
- 곡선 세그먼트 wrote controls a sixth of the line between the vertices beside each end; 부드러운 점
  did so to both edges of the corner; 직선 점 left the corner as it was.
- 경로 열기 at a corner left the path open with its last end 0.1 in right of and below the first, the
  last edge a curve whose control there stands on that end; 세그먼트 삭제 opened the path the same way
  at the vertex the edge leaves and took the edge out.
- 경로 열기 on an edge opened the path at the vertex the edge leaves.
- A handle of a corner dragged from its place a third of the way along a straight edge made the edge a
  curve, its other control two thirds of the way along.

On an ellipse of the same box (`draw_cases.py drive … more`), its vertices at the middles of its sides:

- 점 추가 on the curve from the top to the right added a smooth vertex where the press was. It, the
  vertex after it (both sides) and the vertex before it (the side of the new vertex alone) took handles
  along the line between the vertices beside each, a sixth of that line long; the curve changed with
  them.
- The same curve dragged gained the vertex at the place it was dragged to, its handles by the same
  rule. The vertex before it took both of its handles for that place, and the one after it for the
  place that was pressed.
- 세그먼트 삭제 left the last curve's controls where they were and moved its end alone 0.1 in right and
  down.
- An arrow key moved the shape one screen point with its points shown, ⌫ deleted the shape, and Esc
  left the points with nothing selected. A press inside the shape beside the path left the points
  with the shape selected; one outside it selected nothing.

### Crop fill and fit (`saved/crop.xml`)

A square picture in a 4 by 2 in frame: 그림 서식 › 자르기 › 채우기 wrote `a:srcRect t="25000"
b="25000"`, 맞춤 wrote `l="-50000" r="-50000"`, the frame unchanged both times.

### Warp handles

A 4 by 2 in text box at (3, 2.5) in: `textArchUp` at its default draws its handle at (3.0, 3.5) in,
the box's left edge halfway down; `textWave1` draws its two at (3.0, 2.75) and (5.0, 4.5) in. The
warp's handles stand where its definition puts them over the whole box, the insets left out.

### Freeform (`saved/freeform.xml`)

홈 › 도형 › 자유 곡선, a drag through 91 samples on a half circle of radius 1.5 in and 20 on a
straight run: one open path (`a:noFill`, the theme's line style), framed by the box bounding it,
61 vertices: about one for every two samples, cubic on the curve and lines on the straight run,
with coordinates on whole screen points. The guide pairs and connection sites are written as for a
merge.

### Freeform at three speeds and two zooms (`saved/freeform-speeds.xml`)

`drive.py freeform_speeds`, 2026-10-19 13:06, 78 s in the foreground: one scribble of 131 samples
(the half circle above, a straight run down to the right, a right angle at (7.5, 5.5) in and a
straight run up to the right) drawn with 자유 곡선 once per slide, the pointer moved through every
sample at a set interval (`MOUSE_STEP_MS`):

| zoom (screen points per inch) | ms between moves | vertices | lines |
| --- | --- | --- | --- |
| fit (86.0) | 15 | 77 | 10 |
| fit (86.0) | 40 | 77 | 10 |
| fit (86.0) | 4 | 26 | 4 |
| 60 % (43.0) | 15 | 42 | 5 |

- 15 and 40 ms wrote the same path; at 4 ms PowerPoint received fewer pointer events, so speed
  only matters through the events it receives.
- Half the zoom kept about half the vertices: the simplification works in screen points.
- Every vertex stands within 1.4 screen points of a sample (whole screen points), 3.6 to 32
  points apart at fit (median 6.4).
- The curves are smooth at every vertex (handles in line) but the right angle, where the path
  turns 84 degrees; at 60 % the right angle is drawn with short lines.
- The vertices stand on the display's pixel grid: whole screen points at fit and half points at
  60 % on this display of two pixels to the point. At the right angle the vertex stands one pixel
  off the corner, which is where its 84 degree turn comes from: a line arrives along the first
  run and the cubic leaving it starts along the next samples.
- Mapped back to the samples, PowerPoint kept samples 1 to 7 apart (fit) and 1 to 8 apart
  (60 %), and no two kept vertices stand nearer than 3.6 screen points (7 pixels).

### Strokes: which runs become lines (`saved/strokes.xml`, `saved/strokes-subpoint.xml`)

`drive.py strokes`, 2026-10-19, at fit zoom (86 screen points to the inch): one 자유 곡선 stroke per
slide, a horizontal run of 50, 100 or 200 screen points sampled every 4 points whose middle bulges
up along a circular arc.

PowerPoint receives the pointer on whole screen points: in the first run (15:10, 203 s), with
bulges of 0.125 to 1 point posted at fractions of a point, every vertex stood on a whole point and
a one-point step where the first event rounded differently decided the shape, so a bulge under one
point does not reach PowerPoint (`strokes-subpoint.xml`). The second run (15:15, 195 s) posted
every sample on a whole point, bulges of 0 to 4 points:

| length (pt) | bulge 0 | bulge 1 | bulge 2 | bulge 3 | bulge 4 |
| --- | --- | --- | --- | --- | --- |
| 50 | L | L | CCCL | CCCC | LCCCC |
| 100 | L | CCC | CCC | CLCC | CCCCC |
| 200 | L | CLL | CLC | CCLCC | CCCCL |

(L a line, C a cubic, in path order.)

- An exactly straight run is one line, whatever its length.
- A nearly straight stroke is drawn with 1 to 6 segments, and a line can span samples standing up
  to about one point off it (the 200 point stroke with a one point bulge has a line from (32, 0)
  to (172, 1) over samples on y = 0).
- The half circle scribble above kept a vertex every 1 to 2 samples. One fixed fitting tolerance
  cannot give both: one small enough to keep the scribble's 77 vertices writes 6 to 16 segments on
  these strokes, and one large enough for the strokes keeps 8 vertices of the scribble.
