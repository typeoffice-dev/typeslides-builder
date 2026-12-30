# 3D scenes probe

Settles how PowerPoint for macOS draws the legacy cameras, the light rigs and materials, a light
rig turned by its own `a:rot`, a back face seen from a turned camera, and `legacyWireframe`.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> \
  [--decks <deck>,...] [--materials <material>,...] [--rows <dir>]
```

With `--materials`, the decks hold only the cases of the named materials, and only their rows are
fitted. With `--decks`, only the named decks are written and drawn, and `read.py` reads the decks of
the table below from `sides` to `discs`, `lit-faces`, and `translucent`, `tdiscs` and `depths` read together, into
`readings.json` beside the readings already there; with
`--rows` it writes `harsh1.txt`; when `cylinder`, `discs` and `rigrot3` are read together,
`materials.txt` (the opaque material rows, fitted from the rows `table/materials.rs` holds when
it runs and six random starts; run against the committed rows it returns them byte for byte);
and when `translucent`, `tdiscs` and `depths` are read together, `translucent.txt` (the rows of
`clear` and `translucentPowder`, fitted from three starts); and when `zdepth`, `zdepth2`, `tback`
and `tbackall` are read together, `sheets.txt` (the rows of the materials a face of no depth is lit
by) and `translucent_back.txt` (the translucent back rows that the refit brings closer). After a part fails, `run.sh` stops when
PowerPoint shows a window on screen that the reference tool could not cancel
(`../screen-windows.swift`).

`make_decks.py` (python-pptx and lxml) writes the decks below, each split into parts of at most
100 slides, since a longer part sometimes stopped at an empty dialog in `testing/reference
render`. `run.sh` has PowerPoint draw every part through that tool, one part per lock hold, and
`read.py` (numpy, scipy, Pillow, poppler's `pdfimages`) writes `readings.json`; with `--rows` it
also writes the fitted rows as Rust text for the tables under TypeCORE's
`crates/typecore-render/src/three_d/table`. Set `TYPESLIDES_REFERENCE` to a built `reference` binary to
skip `cargo run`. The fits take about an hour on four processes; `read.py` keeps each stage in
`<work-dir>/stage-*.json` and resumes from it.

PowerPoint embeds each 3D shape in its PDF as a 300 ppi image with a soft mask. The readings take
those images, not a page raster: two cases are the same when their images hold the same pixels,
and a colour is read over white, as the page shows a translucent material.

| Deck | What it holds |
| --- | --- |
| `ident` | every rig on a `warmMatte` and a `legacyPlastic` disc, every material under `threePt` and `legacyNormal1`, every legacy and oblique camera on an extruded rectangle |
| `lights` | every legacy rig with every current material, `legacyPlastic` and `legacyMetal`, and every current rig with `legacyPlastic` and `legacyMetal`, on a #808080 and a #4472C4 disc; legacy rigs turned to `r`, `b` and `tl` |
| `rigrot`, `rigrot2` | discs under `a:lightRig/a:rot`: twenty rotations of three rigs, some under two directions; every rig under six rotations |
| `cams` | every legacy camera on a #808080 rectangle with a #C00000 extrusion 0.25, 0.5 and 1 in deep, at three sizes and places |
| `backdisc` | the `lights` pairs on discs carrying a circle `a:bevelB`, seen from `lon` 180 |
| `back-cur`, `back-leg` | a #4472C4 2 in square with a 6 pt extrusion seen from behind from 25 views, for every current or legacy rig with every current material, `legacyPlastic` and `legacyMetal` |
| `wire`, `wire2` | `legacyWireframe` under several cameras, with a bevel, a contour, a line, text and a gradient |
| `sides` | a 3 by 2 in rectangle extruded 0.5 in, on #808080 and #4472C4, under every oblique camera, `isometricTopUp` and five turned fronts, for nine rigs and four materials; the rig turned through seven directions; an octagon |
| `cylinder` | a disc 2.5 in across extruded 1 in, on #808080 and #4472C4, from `lat` 40 and -40, `lon` 40 and -40, `obliqueTopLeft`, `obliqueBottomRight`, `legacyObliqueTopRight` and `legacyObliqueBottomLeft`, for every rig with every current material, `legacyPlastic` and `legacyMetal` (`cylinder-pilot`: three pairs) |
| `wire3` | `legacyWireframe` with a bevel alone under four cameras, and ellipses, a rounded rectangle, a triangle, a hexagon, a wave, a donut and a can extruded under `isometricLeftDown` and `obliqueTopRight` |
| `turned` | `threePt`, `harsh`, `soft` and `legacyHarsh3` turned by none, (30, 0, 0), (0, 30, 0) and (20, 40, 60): the `back-cur` square from 25 front and 25 back views, and a disc from three turned cameras |
| `harsh1` | `legacyHarsh1` / `metal` from the 25 back views on #808080 and #4472C4, and bottom-bevelled discs of three rigs with three materials |
| `rigrot3` | `threePt`, `flat` and `sunset` with every current material on #808080 and #4472C4 discs under the seven rotations of `rigrot2` |
| `fronts`, `fronts2` | the `back-cur` square seen from in front, from a 7 by 7 grid of views and the off-axis isometric presets, for `threePt`, `flat` and `sunset` with every current material; a 12 pt circle bevel under `threePt` |
| `discs` | every rig with every current material, `legacyPlastic` and `legacyMetal` on a #808080 and a #4472C4 disc, unturned |
| `translucent` | a 2.5 in disc extruded 1 in with a #808080 face and a #FF0000 or #0000FF extrusion in `clear`, `powder` and `translucentPowder` under `threePt`, `flat` and `sunset` from `lat` 40 and `obliqueTopLeft` (`matte` under `threePt` beside them), and a #808080 square with no depth turned by (20, 30, 0) |
| `tdiscs` | every rig with `clear`, `powder` and `translucentPowder` on a #4472C4 disc |
| `sheets` | a #4472C4 2 in square with no depth from the 25 front views, for `clear`, `powder` and `translucentPowder` under `threePt`, `flat` and `sunset` |
| `depths` | a #808080 2 in square extruded 0, 1, 3, 6, 18 and 72 pt, straight on and from (20, 30), in `clear`, `powder`, `translucentPowder` and `matte` under `threePt` |
| `domes` | ellipses 0.5, 1 and 3 in across domed by a circle bevel as wide and high as their radius (a chart's 3D bubble), `warmMatte` under `threePt`, and the 3 in one in `clear` |
| `zdepth` | a #808080 and a #4472C4 2 in square with no depth and with a 6 pt extrusion in every material, under `threePt` from five views and under `flat`, `sunset` and `harsh` straight on |
| `zdepth2` | the `zdepth` squares of the ten materials with an edge or a sharp lobe from six steep views under `threePt` and from (30, 45) under `harsh`, `soft` and `balanced` |
| `tback` | a #4472C4 and a #808080 2 in square with a 6 pt extrusion seen from behind from nine views, in `clear` and `translucentPowder` under six rigs, and the `backdisc` disc in both under three |
| `tbackall` | every rig with `clear` and `translucentPowder`: the `backdisc` disc on #808080 and #4472C4 and the `back-cur` square from its 25 back views |
| `tpersp` | a #808080 2 in square with a 0.5 in #FF0000 extrusion, and the `tclip` rectangle's bevel alone, in `clear`, `translucentPowder` and `matte` through an orthographic and a perspective camera turned by (20, 30) and (0, 45) |
| `tbackflat` | `flat` / `translucentPowder` from behind on a #4472C4 and a #808080 2 in square with a 6 pt extrusion from 81 views (`lat` -60 to 60, `lon` 120 to 240, 15 degrees apart), and the `backdisc` disc in both |
| `tbevdepth` | a matte #808080 2 in square with an 18 pt extrusion, a 20 pt top or bottom bevel, both or neither, from (0, 45), (0, 225) and (35, 0) |
| `tbevcams` | the `tbevdepth` square through `obliqueTopLeft`, `obliqueBottomRight`, `legacyObliqueTopRight`, `legacyPerspectiveTopLeft` and `legacyPerspectiveBottomRight` |
| `lit-faces` (`make_lit_decks.py`) | under every current rig, squares in `powder` on #808080, #4472C4 and #964305, in `translucentPowder` and in `warmMatte`, each flat, with a bevel, with a depth, with both and with both under a turned rig; under `contrasting`, the `powder` square with one thing changed at a time (a deeper solid, a wider bevel, a contour, the 3D format of an effect style) |
| `tclip` | a #4472C4 3 by 2 in rectangle with a 20 pt bevel in `clear` and `translucentPowder` under a perspective camera turned by (20, 30), and with the bevel at its bottom seen from (15, 200) |

A disc is a 3 in ellipse carrying a 0.6 in circle bevel, whose profile gives a known normal at
every point. The front of a shape, its bevel and its extrusion's sides are lit by the rig's
lights as [MS-OI29500] 2.1.1274 lists them, the legacy rigs as 2.1.1324 does (`table/rigs.rs`) through one row per material
(`table/materials.rs`): a scale on the rig's diffuse light, two lobes on its specular lights and
a mix toward a grey as the surface turns from the eye (`three_d/light/mod.rs` `shade_seen`). A
material row is fitted under every rig at once on the `cylinder` sides, the `discs` discs (every
third sample) and the `fronts` squares (weighted 1, 0.25 and 3), with each material's form held
(`MATERIAL_FORMS`); the turned discs of `rigrot3` are left out of the fit and read against it. A
back row is fitted to a grey and a blue disc seen from behind with an ambient term, three
diffuse lights and two specular lobes, its normals reflected through the face; a coloured rig
adds per-channel strengths with the row's directions held. A fit holds every light at most
10 degrees below the face. A back glance row (two lobes that
change a face's colour only as the view leaves its axis) is fitted to a pair's 25 back views and
kept when it brings them at least half a level closer on average.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.1, `pdfimages` 25.12.0.

- `legacyMatte` draws pixel for pixel as `matte` (under `threePt` and
  `legacyNormal1`), and `legacyObliqueFront` as `orthographicFront`. `legacyWireframe` draws the
  same under both rigs. No legacy rig draws as a current one, and `legacyPlastic` and
  `legacyMetal` as no current material.
- Legacy oblique cameras shear depth by half of it along an axis and by half of it along a
  diagonal (0.5 / sqrt 2 per axis): 0.25, 0.5 and 1 in of depth reached 38, 75 and 150 px at
  300 ppi along an axis and 27, 54 and 107 px per axis on a diagonal, whatever the shape's size
  and place. Every oblique camera, current or legacy, lights the face as seen down its shear:
  #808080 under `threePt` drew 135 through `obliqueTop` and 180 through `legacyObliqueBottom`
  where straight on draws 138.
- Legacy perspective cameras keep the face where it is and draw the depth toward an eye in
  front of it, past the shape's edge on each side the preset names: the eye stood
  3106, 2989, 2996, 3002 and 2989 px (300 ppi) in front and 424, 406, 405, 411 and 406 px past
  the top edge across the `legacyPerspectiveTop` cases (the 0.25 in case reads least surely),
  which `typecore-render` takes as 10 in and 1250000 EMU (34.72 mm). The face is shaded as
  seen from that eye point by point.
- Legacy rigs are uncoloured (no spread between channels on a grey disc) and turn with
  `dir` as a current rig does: `r` and `b` drew the `t` disc turned, within
  0.10 of a level on average.
- The lights of [MS-OI29500] 2.1.1274's rig table (learn.microsoft.com, page updated
  2024-04-16, read 2026-10-18), with `l` = (dy, dx, -dz) of each printed direction `d` and each
  diffuse light adding `colour * max(0, scale (n . l) + offset)` to the ambient, draw every current
  rig's matte sides 0.17 to 1.05 levels off on average and its matte discs 0.17 to 1.24
  (`rig_table_matte`). The legacy rigs' key and fill do the same, 0.29 to 1.09 on the sides and
  0.76 to 1.17 on the discs, once the fill of `legacyFlat` and `legacyNormal` wraps as `soft`'s
  light does (scale and offset 0.5; ODRAW's planar fill); with the scale of 0.5 and no offset
  that LibreOffice's transcription gives, their sides are 15.2 to 36.6 off. Microsoft's page and
  LibreOffice's `scene3dhelper.cxx` differ for `soft` (0.5 / 0.5 on the page), `morning` and
  `twoPt`; the page draws PowerPoint's sides.
- A material takes every rig's light alike. One row per material (a scale on the diffuse light,
  two lobes on the specular lights, a mix toward a grey as the surface turns from the eye; root
  mean square per channel, median over the rigs):

| Material | `cylinder` sides | `discs` | `fronts` | `rigrot3`, held out |
| --- | --- | --- | --- | --- |
| `matte` | 0.6 | 0.8 | 0.5 | 0.9 |
| `warmMatte` | 0.7 | 0.9 | 0.7 | 1.1 |
| `plastic` | 0.6 | 0.9 | 0.7 | 1.3 |
| `softmetal` | 0.7 | 1.9 | 3.1 | 3.2 |
| `metal` | 0.9 | 1.7 | 1.7 | 2.8 |
| `flat` | 0.7 | 1.4 | 0.9 | 2.1 |
| `dkEdge` | 0.6 | 1.9 | 2.3 | 4.5 |
| `softEdge` | 0.9 | 1.5 | 0.8 | 2.6 |
| `powder` | 1.0 | 1.3 | 1.3 | 1.9 |
| `legacyPlastic` | 0.7 | 1.0 | - | - |
| `legacyMetal` | 0.7 | 3.7 | - | - |

  `metal` mixes toward white by about `(1 - n . v)^4` and `softEdge` by `(1 - n . v)^4.4`; `dkEdge`
  and `flat` darken toward black, and `flat` takes no light at all. The legacy materials' lobes
  peak halfway between the light and the eye (`legacyPlastic` on the sides, worst rig: 22.1 levels
  off with a lobe on the light's reflection, 1.1 with the half vector); the current materials'
  peak where the reflection meets the eye (`metal`, worst rig: 8.2 against 31.3).
- `powder` with a depth is lit as a paler fill: 49 % white is mixed into the fill before any light
  falls on it, and as the surface turns from the eye the result is mixed toward white. Without a
  depth the fill is lit as it is. #808080 straight on under `threePt` draws 179 without a depth and
  245 with one. A bevel, a depth, both, a deeper solid, a wider bevel, a contour, a turned rig and
  the 3D format of an effect style all draw the same front face (`lit_faces`); the two rows are 1.1
  levels off on these squares on average and 2.9 at worst.
- `clear` and `translucentPowder` are translucent: PowerPoint's picture of them carries an
  opacity (its soft mask) that depends on the surface's turn from the eye alone, the same under
  every rig and at every depth: `1.001 - 0.903 |n . v|` for `clear` and `0.703 |n . v| - 0.004`
  for `translucentPowder`, 0.42 and 0.39 levels of 255 off per pixel over the `tdiscs` discs.
  `powder` is opaque. The colour under the opacity is the material's lit colour with the
  specular light added over the opacity (divided by it in the picture), so a lobe brightens the
  surface as a reflection on glass does. Fitted on the `tdiscs` discs and the `fronts` squares
  (taken back through the opacity), what a row shows over a slide, premultiplied per channel, is
  0.93 and 0.88 levels off at the median over the rigs for `clear` and 0.75 and 0.70 for
  `translucentPowder` (`translucent_rows`).
- What shows through: the face, the extrusion's sides facing the eye and those facing away (seen
  from inside), each at its own opacity, composited farthest first; the back face is never drawn.
  From `lat` 40 a `clear` cylinder drew 79 / 255 where its face lies over the back face (the face
  alone), 153 where it lies over the far inner wall (the wall at 0.42 under the face at 0.31) and
  107 where the near wall lies over the slide (`through`); an extrusion of #FF0000 or #0000FF
  changed no pixel of the first.
- A shape with no depth at all (no extrusion and no bevel) draws these materials otherwise:
  #808080 `powder` straight on 180 where every depth from 1 pt to 72 pt drew 246, `clear` 133
  against 122 and `translucentPowder` 201 against 199, with the opacity unchanged; `matte` draws
  133 at every depth (`depths`). A bevel alone counts as depth.
- The depth switches five materials (`depth_pairs`, largest level difference over the `zdepth`
  and `zdepth2` cases, premultiplied): `powder` (119), `metal` (73), `legacyMetal` (69),
  `translucentPowder` (16) and `softEdge` (12); every other material, `clear` included, draws
  within 2.6. Such a face takes no mix toward a grey as it turns from the eye, and its lobes
  change: a row of six terms per material with no edge (`sheet_rows`) draws `powder` 1.0 level
  off on average (4.2 at worst), `translucentPowder` 1.1, `softEdge` 0.6, `metal` 1.7
  (4.0 on the steep views) and `legacyMetal` 1.6 (4.3).
- A turned solid's top bevel rises from the outline, as far behind the face as the bevel is
  high, to the face; the sides run from there as deep as the extrusion and a bottom bevel closes
  them to the back face (`tbevdepth_silhouettes`, slide pixels at 96 dpi): from (0, 45) a 20 pt
  bevel alone reached 19 px past the flat face's near edge and stopped 11 px inside its far edge,
  where the circle profile bulges, and drew no side. Bevel-only squares drawn that way (`tpersp`)
  are 0.6 to 2.0 levels off on average; the extruded ones, translucent sides included, 0.2 to 1.2
  under both cameras.
- Oblique and legacy perspective cameras build the solid the same way (`tbevcams_silhouettes`):
  through `obliqueTopLeft` a 20 pt bevel alone put the outline 5 px up and left of the flat
  square and its lower right edge 4 px inside it. Drawn in depth, the bevelled squares are 1.1 to
  2.0 levels off on average through all five cameras, the extruded and plain ones 0.1 to 0.5, and
  a contour goes round the outline where it lies in depth.
- `flat` / `translucentPowder` from behind (`tbackflat_views`) brightens to white at `lat` 30,
  `lon` 120 to 150 and at `lon` 210 to 240 with a darker band between them at `lat` -15 to 0,
  `lon` 150 to 165; its glance row refitted on all 81 views on both fills, one-sided where a
  channel is clipped, is 7.2 levels off (the row fitted on 25 views, 11.1). Lobes that only add
  light do not draw the band, and freeing the back row's lobes to reach it (3.5 on the views)
  took the disc from 9.6 to 34 (`flat_powder_glance`). A third, signed glance lobe darkens the band
  (views 5.3) and a glance lobe on the opacity does too (5.9), but no glance term reaches the disc,
  seen straight from behind, and an opacity lobe on the surface's own normal settles at no change
  there, so the disc stays at 9.6 and the row keeps two lobes (`flat_powder_band`).
- A translucent back face carries its front's opacity: the `tback` squares from behind follow
  `1.001 - 0.903 |n . v|` and `0.703 |n . v| - 0.004` within 0.6 of 255 (`back_coverage`). A back
  row fitted over white is then what the face shows premultiplied, which the renderer takes back
  through the opacity. Refitted on `tbackall` (`translucent_back_rows`, the disc and the views
  before and after), 13 rows of 8 pairs bring the views at least half a level or the disc a level
  closer and are taken; the 54 pairs' views are 0.73 levels off at the median, 6.8 at worst
  (`flat` / `translucentPowder`).
- A dome (a circle bevel as wide as the radius) drew smoothly in PowerPoint and darkened over its
  last 2 percent of radius to the colour of a side facing the same way.
- With these rows the `turned` squares seen from in front under `threePt`, `harsh`, `soft` and
  `legacyHarsh3` turned by none, (30, 0, 0), (0, 30, 0) and (20, 40, 60) are 0.25 to 1.01 levels
  off on average over 25 views (`turned_squares_front`; `threePt` turned by (20, 40, 60): 0.96).
- The back rows for the 186 pairs of `lights` are 0.6 to 19.3 off (median 3.8); the
  coloured rigs' back strengths 2.7 to 6.3, where one gain drew 3.6 to
  12.0. The reflected-normal reading holds: the current back rows draw these discs
  1.8 to 14.0 off (`threePt/warmMatte` 9.5, `soft/matte` 1.8, `harsh/metal` 14.0, `flat/plastic` 10.8, `balanced/clear` 10.2).
- Without a back glance row a face seen from behind was up to
  137.5 levels off on average over the 25 views:
  `clear`, `powder` and `translucentPowder` brighten toward white as the view leaves the axis,
  alike on either side of it. With the 261 rows kept every pair is within 5.0 but
  `legacyHarsh1` / `metal` (12.7, no row brought it closer); the 20 pairs whose rows
  `glances.rs` holds (`BACK_GLANCES`) are within 8.4 but `flat` / `powder` (12.0).
- A light rig's `a:rot` replaces its direction: under each of three rotations a rig drew
  the same pixels under `t` and `r`, and `rev` 90 draws as the direction `r`. The renderer turns
  every light by the rotation's inverse; the `rigrot3` column above reads the turned discs.
- `legacyWireframe` draws black lines one pixel of the 300 ppi image wide
  (1.004 of a pixel of ink per pixel of outline): the face's
  outline, the back's outline as deep as the extrusion and an edge from each corner to its twin,
  hidden ones included, and nothing of the fill, line, bevel or sides. A contour (black, its own
  width) and the text are drawn.
- On a curve `legacyWireframe` draws an edge from every point of PowerPoint's own flattening of
  it: from the start of each curve segment, steps whose chord sags 0.03 pt (an eighth of a pixel
  at 300 ppi) from the curve at the local radius, the last two of each segment halved. The edges
  of discs 1, 3 and 6 in across stood 4.66, 2.70 and 1.90 degrees apart (80, 136 and 192
  edges), and those of a 4 by 2 in ellipse 2.33 degrees apart at its narrow ends and 3.31 on its
  flat sides. A bevel with no extrusion is wired as a box as deep as its height.
- An extrusion's sides are lit as the face is. With a material that holds no lobe a side draws
  the same colour under every camera, oblique, legacy or turned (a #808080 left side under
  `threePt` / `matte`: 74, which the rig table gives); a lobe adds light reflected off the side
  from behind the face toward the eye (`warmMatte`: 111 through `obliqueTopLeft`, 74 from `lon`
  -30).
- A rig's `a:rot` reaches the back lights mirrored through the face: the `turned` squares seen
  from behind are 0.6 to 4.9 levels off on average over 25 views per rig and turn, where the turn
  applied as it stands drew 7.3 to 121 off.
- `legacyHarsh1` / `metal` from behind draws 6 of #808080 on the axis and brightens as the view
  leaves it, alike on either side (28 at `lat` 45 `lon` 130). Its back row and glance row fitted
  on the bottom-bevelled disc and the 50 views together draw the views 1.2 off (the disc fit alone,
  12.7), the disc 22.1 off against 14.8.

`typecore-render` pins these in `three_d/tests` (`a_legacy_perspective_camera_keeps_the_face_and_draws_the_depth_toward_its_eye`,
`an_oblique_camera_lights_the_face_as_seen_down_its_shear`,
`a_legacy_rig_or_material_lights_the_face_as_powerpoint_did`,
`a_back_face_seen_from_a_turned_camera_takes_powerpoints_colour`,
`a_wireframe_draws_the_edges_of_its_solid_alone`,
`a_wireframe_draws_an_edge_at_every_point_powerpoint_flattens_a_curve_to`,
`a_bevel_alone_is_wired_as_deep_as_it_is_high`,
`an_extrusions_sides_take_the_light_powerpoint_gave_them`,
`a_clear_shape_is_drawn_translucent_with_its_extrusion_colour`,
`a_domed_disc_keeps_every_bevel_strip_inside_it`,
`a_projected_translucent_face_stops_at_its_bevel`,
`a_translucent_face_under_perspective_is_its_colour_across_it_alone`; `tests/translucent.rs`:
`a_face_with_nothing_behind_it_takes_powerpoints_colour`,
`a_translucent_back_face_shows_the_slide_through_it`,
`a_clear_back_face_under_flat_takes_powerpoints_colour_from_every_side`,
`a_bevel_alone_seen_turned_draws_no_side`,
`a_translucent_powder_back_under_flat_takes_powerpoints_colour_far_off_its_axis`,
`an_oblique_camera_draws_a_bevel_in_depth`, `a_contour_follows_the_outline_where_it_lies_in_depth`), `three_d/light/tests.rs`
(`a_rig_turned_in_space_lights_the_face_as_powerpoint_did`,
`a_turned_rig_seen_from_a_turned_camera_lights_the_face_as_powerpoint_did`,
`a_legacy_rigs_planar_fill_wraps_round_the_sides`, `a_metal_side_whitens_toward_a_grazing_view`,
`a_legacy_materials_lobe_peaks_halfway_between_the_light_and_the_eye`,
`a_back_face_under_a_turned_rig_takes_powerpoints_colour`,
`a_legacy_harsh_metal_back_face_takes_powerpoints_colour`,
`a_powder_face_with_a_depth_is_lit_as_a_paler_one_without`) and `three_d/table/tests.rs`
(`the_legacy_rigs_are_ms_oi29500_2_1_1324s`).
