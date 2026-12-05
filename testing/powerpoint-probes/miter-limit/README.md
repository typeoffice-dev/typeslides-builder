# Miter limit probe

Settles how PowerPoint for macOS turns a miter join's `lim` (`a:miter/@lim`) into the limit it
draws with.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_deck.py` (python-pptx and lxml) writes one slide per case, each holding four open chevrons
of custom geometry stroked 12 pt in `4472C4` with a flat cap and a miter join, apex angles 90, 60,
36 and 20 degrees (miter ratios 1.41, 2.00, 3.24 and 5.76). `run.sh` has PowerPoint draw the deck
through `testing/reference render` and `read.py` writes `readings.json`: the miter limit each
page's PDF states with the `M` operator, and how far each stroke reaches above its apex in the
96 dpi PNG, with whether that is the miter's reach (half the width / sin(angle / 2)) or the
bevel's (half the width * sin(angle / 2)).

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, PNGs by pdftocairo 25.12.0; PowerPoint
was driven for 29 s, together with `picture-tile` and `blip-fill-effects`.

| `lim` | PDF limit | 90° | 60° | 36° | 20° |
| --- | --- | --- | --- | --- | --- |
| not stated | 8 | miter | miter | miter | miter |
| 0 | 1 | bevel | bevel | bevel | bevel |
| 100000 | 1 | bevel | bevel | bevel | bevel |
| 150000 | 1.5 | miter | bevel | bevel | bevel |
| 200000 | 2 | miter | miter | bevel | bevel |
| 300000 | 3 | miter | miter | bevel | bevel |
| 400000 | 4 | miter | miter | miter | bevel |
| 800000 | 8 | miter | miter | miter | miter |

The limit is `lim / 100000`, held at 1, as a ratio of the miter's length to the line's width (the
PDF and SVG sense: a join whose ratio is at most the limit is mitered); a miter stating no `lim`
takes 8. `typeslides-render` draws the same joins on every case (the reach in its PNG through
`typecore-svg` and rsvg-convert matched PowerPoint's to the pixel), and
`a_miter_limit_is_read_as_a_ratio_of_the_lines_width` in
`crates/typeslides-render/src/slide/tests.rs` pins the limits.
