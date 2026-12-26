# Transition geometry probe

Reads where a transition draws each point of its two slides, and how bright, from PowerPoint's movie.

```bash
python3 -I make_deck.py <work-dir>/transitions-content.pptx content
../playback/run.sh <work-dir>/transitions-content.pptx <work-dir>/transitions-content.mp4
python3 -I read.py <work-dir>/transitions-content.mp4 <work-dir>/transitions-content.json <out-dir>
```

Every slide is one picture whose colour names the slide and the point, so that each pixel of a frame tells
which slide it shows, which point of it and how bright. The kinds of deck are listed in `make_deck.py`.

## Results

PowerPoint 16.114 for Mac, macOS 26.6. `W` and `H` are the slide's width and height, `u` the share of the
transition's length, linear in time. The corners of each plane were fitted frame by frame, and one camera
`D = 1.5 H` before the slide's plane fits all of them. A plane that comes `z` nearer keeps `1 - z / D` of its
opacity.

- `doors`: whole slides on black. `q = min(2 u², 1)`: the outgoing slide parts at its middle, each half turns
  90 q degrees about its outer edge and comes `D q` nearer; the incoming one comes from `D (1 - q)` behind.
- `window`: the backgrounds cross-fade on half a wave of the cosine, the content moves as in `doors` with `1.8 H`
  for the distance and `90 x 1.8 H q / D` degrees; the incoming content has the opacity `u`.
- `flythrough`: the backgrounds cross-fade as in `window`; the outgoing content comes `1.8 H e` nearer and the
  incoming one from `1.8 H (1 - e)` behind at the opacity `u`, `e` quadratic in and out.
- `warp`: whole slides on black, the same with `D`; the incoming slide is opaque.
- `conveyor`: the backgrounds cross-fade; the content leans 15 degrees and goes `0.2 H` back over the first
  0.32 of the length, moves `1.1 W` aside, quadratic in and out, and comes back over the last 0.32.
- `gallery`: whole slides on black, as `conveyor` but `0.36 H` back, over a reflection `0.01 H` below them. A
  point `v H` over the lower edge is reflected with `(1 - v)^9.6` of its light.
- `prism`: whole slides on black, on neighbouring faces of an upright prism of five faces that turns by 72
  degrees along half a wave of the cosine, the edge between the two staying in the slide's plane.

- `pan`: the backgrounds cross-fade; both contents move by one slide together, on the morph's curve
  (`docs/design/playback.md`, 「모핑」).
- `reveal`: the backgrounds cross-fade; the content of the outgoing slide shows over the first half of the length,
  that of the incoming one over the second. The outgoing goes `0.06 H u` to the left and `0.12 H u` nearer, the
  incoming comes from `0.06 H (1 - u)` to the right and `0.12 H (1 - u)` before the slide. A point fades over 0.4
  of the length along half a wave of the cosine, the far side 0.1 later: across the slide from the right for the
  outgoing one, from the left for the incoming one.
- `flash`: a colour `c` is drawn `c (1 + 3.05 k) + k` in sRGB. `k` rises evenly from 0 at 0.013 to 0.108 at 0.115,
  where the slide turns white; from 0.148 to 0.893 it falls evenly from 1 to 0. The incoming slide stands from
  0.21 on.

The slides of 4:3 (`narrow`) tell what goes by the slide's width: the step of 1.1 W, the face of the prism and
how far the cards of the switch go aside. Everything else goes by its height, but for the flip, whose way back
differs with the shape of the slide.

### Cards

In every frame of `flip`, `switch` and `ferris` the pose of each slide, how far its middle has gone in three
directions and how far it is turned about three axes, is the one whose picture lies nearest to the frame. The
courses of `flip` and `switch` are curves of a few numbers fitted to the poses
(`docs/design/playback.md`, 「카드의 진행」). The corners drawn by them lie from those of the poses, in pixels of a
picture 1080 high:

| | mean | most |
| --- | --- | --- |
| `flip`, 16:9 | 9.9 | 30 |
| `flip`, 4:3 | 4.7 | 25 |
| `switch`, outgoing | 3.2 | 9.4 |
| `switch`, incoming | 1.8 | 3.8 |

- `flip`: one card on black, whose right side goes away. It loses light by how far it leans from facing the
  viewer: 0.98 facing, 0.81 at 60 degrees, 0.71 edge on.
- `switch`: two cards on black that go aside, the outgoing to the right and the incoming to the left, and swap; at
  0.585 of the length the incoming one comes to the front.
- `ferris`: the backgrounds cross-fade; the outgoing content comes nearer and passes below, the incoming one
  comes from the upper left, turned in its plane by 30 degrees half way. The two have no axis in common, and no
  rule of a few numbers is known for them: the fitted model of `docs/design/playback.md` 「맞춘 전환」 draws them.

The options (`content-options`, `inverted`):

- `dir="r"` is the mirrored motion (`conveyor`, `ferris`, `pan`, `prism`); `u` and `d` turn the prism about a
  level axis, the slide's height for the size of its faces.
- `prism` with `isContent`: the same motion of the content, the backgrounds cross-fading behind it.
- `prism` with `isInverted`: the prism from inside. With `F` the size of a face, its axis stands 0.735 F before the
  slide, which leaves a gap of 0.07 F between the faces, and it goes back by `sin^2(pi u)` of
  0.522 F turning to a side (0.521, 0.524 and 0.522 where `F` is 1.778, 1.333 and 0.748 H) and of 0.386 F turning up
  or down (0.383, 0.385 and 0.390 on slides of these widths).
- `window` with `dir="horz"`: parts at the level middle; the distance and the turn stay.
- `flythrough` with `dir="out"`: the outgoing content goes away and the incoming one comes from before the slide;
  distance, course and opacities stay.
- `flythrough` with `hasBounce`: `(u / 0.79)^2` to 0.79 of the length, then past the place and back,
  `1 + 0.034 exp(-0.8 s) sin(2 pi s)` over the rest `s`.

### Pieces

- `honeycomb`: both slides stay flat to the viewer and turn, grow or shrink about in their plane, the outgoing one
  over the incoming one on black. Each has a mask of upright hexagons, nine across in rows `H / 8` apart, that go
  and come one by one, and what lies between them is wiped. The order of the hexagons is the same in every
  export and at 4:3, and no rule is known for it: the fitted model of `docs/design/playback.md` 「맞춘 전환」 draws the
  transition.
- `glitter` (`dir="l"`, `pattern="diamond"`): diamonds two cells wide and high at every other point of a grid of
  `W / 60` by `H / 30`, the outgoing slide on their front and the incoming one on their back, on black. Each turns
  half way round about its upright middle, the right side going away, evenly over 0.36 of the length from
  `-0.0078 + 0.4569 x + 0.2014 r`: `x` its place across the slide, `r` the next number of the checker's sequence.
  The numbers go to the rows in pairs from the bottom, 62 to a pair, left to right, to the lower row and
  the upper one by turns. The camera and the light are those of the checker.
- `vortex` (`dir="r"`): cells, 128 across and 100 down, on black, both slides at once in the order of their depth.
  A cell of the outgoing slide turns by `phi = clamp(4.39 u - x - 0.25 r3, 0, pi)` radians about an upright line in
  the slide's plane, `x` the cell's middle across the slide; its right end goes away where the line stands to its
  left. The line stands `W (2 r1 - 1)` from the slide's middle. `r1`, `r2` and `r3` are the next three numbers of the
  checker's sequence, the cells row by row from the bottom, left to right; `r2` changes nothing in this
  direction. The cell shows up to 90 degrees. One of the incoming slide has `1 - u` for `u` and turns the other
  way. Camera and light are the checker's: the light read off cells seen whole lies within 0.01 of it to 65
  degrees. With the clock 0.0025 off the drawing differs from the frames twice as much.
- `shred` (`pattern="strip"`, `dir="in"`): 25 upright strips on black, both slides cut alike, the light unchanged. The
  numbers `r` are the checker's sequence, `R = 0.1 + 0.8 r`.
  - The cuts, 24 down to 1, take three each: the lower part stands at `b = (i - 0.5 + R1) / 25` of the width; the
    cut jumps aside `R2` of the height above the lower edge; the upper part stands at `b + R3 (c - b)`, where `c` is the
    next cut's upper part if this one jumps more than 0.07 higher than that, else its lower part. The fitted cuts lie
    within 2 of 1920 pixels of it; from 0.03 to 0.12 the margin gives the same cuts.
  - Then the strips from the left take two each: the distance `0.05 + 0.375 r4` along the slide's normal, the first
    towards the viewer, the second away and so on, and the speed `0.5 + r5`.
  - The outgoing slide has the first 0.6 of the length, `t` its share of that; the incoming one the rest, with `t`
    counted from the end. The camera stays turned to the slide's middle and moves on a straight line from
    `(0, 0, 1.5 H)` by `(0.7, 0.6, 0.35) H` left, up and away, quadratic in and out over `t`.
  - A strip stands at its distance times `E(t / 0.8)^2`, for the incoming slide `E(t / 0.6)^2`, `E` quadratic in and out
    (rms 0.003 and 0.005), and flies on by its speed times `7.4 x^6 H`, `x` the share of 0.8 to 0.995 of `t`, for the
    incoming slide of 0.6 to 1.
  - Drawn so, the frames of the outgoing slide differ from the movie by 0.0001 to 0.0025 of the range in the mean.

## Courses

`courses.py` reads the moving edge of the cover, the pull and the comb in the `classic` movie.

```bash
python3 -I make_deck.py <work-dir>/transitions-classic.pptx classic
../playback/run.sh <work-dir>/transitions-classic.pptx <work-dir>/transitions-classic.mp4
python3 -I courses.py <work-dir>/transitions-classic.mp4 <work-dir>/transitions-classic.json
```

- A cover and a pull leave slowly, pass the middle fast and stop slowly. Left and right share a course, so do up
  and down; the way towards a corner has its own across and down, and a pull towards a corner is over at 23/47 of
  the length. A cubic ease over a part of the length lies within 0.008 of the way of each, the cover towards a
  corner within 0.016 (`docs/design/playback.md`, 「덮기, 당기기와 빗의 진행」).
- A comb's bands speed up evenly from rest: across, seven, the lowest from 0.020 and each next 0.0476 later, over
  0.6287 of the length; down, ten from 0.162 together, over 0.4716.
- The wipe, the strips, the split, the wheel, the wedge, the circle, the diamond, the plus, the zoom and the push
  lie within 0.001 to 0.01 of their rules (`docs/design/playback.md`).
