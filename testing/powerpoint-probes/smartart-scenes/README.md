# SmartArt scenes probe

Settles how PowerPoint for macOS draws what a SmartArt states of itself as a whole: the 3D scene of
its quick style (`dgm:styleDef/dgm:scene3d`), its background (`dgm:bg`) and its outline with its
effects (`dgm:whole`).

```bash
python3 -I make_decks.py <out-dir>
```

`make_decks.py` writes `smartart-scenes.pptx`, one SmartArt a slide, each with a data model, a layout,
a quick style and colours of its own: five rectangles of five colours and a line 6 pt wide in a frame of
6000000 by 4500000 EMU, spread over the frame, or in its upper left corner so that the centre of the
shapes and that of the frame lie apart. PowerPoint lays a SmartArt out anew whenever it opens a deck, so
the deck holds no drawing part: PowerPoint exports the deck as a PDF and saves a copy, and the copy's
drawing parts hold the shapes its pages show.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.1.

- The scene of the whole is a group's: its camera turns and zooms all shapes and connectors as one and
  its rig lights them. They turn about the centre of the box they take together, not about the frame's
  centre: at half size in the corner the centre stood at (1300, 1205) thousand EMU of the frame, where
  the shapes' box has it at (1300, 1200) and the frame at (3000, 2250). The box takes a shape turned by
  90 degrees by the box covering it, and connectors too. With a 6 pt line reaching past the nodes the
  centre stood 10 thousand EMU, a pixel, beside that of the boxes, by the width of the line; the
  renderer takes the boxes without the width of their lines.
- A whole scene that states nothing but the default one (`orthographicFront`, lit by `threePt` from
  `t`) counts as none: the shapes stand in the scenes their style labels state, and a label's `sp3d`
  without a scene of its own draws flat. Another light, a turned light and a light turned by stated
  zeros each count as a scene, which lights every `sp3d`.
- Under any other whole scene the shapes' own scenes are left aside and their own `sp3d` is used.
- Words are seen with their shape under a turned, off-axis or perspective camera, its zoom included.
  Under an unturned `orthographicFront` with a zoom they stay at their place and size without the zoom
  and are cut off by their shape; the renderer zooms them with the shape. PowerPoint's own quick styles
  hold no such camera.
- `dgm:bg`'s fill is the frame's rectangle, flat and outside the scene, behind the shapes. Its effects
  fall on it alone, and draw nothing without a fill.
- `dgm:whole`'s line is the frame's rectangle, flat and outside the scene, in front of the shapes.
- `dgm:whole`'s effects are a group's: one shadow falls from the background, the shapes, the connectors
  and the outline together. In a 3D scene the shadow of each solid lies in the scene, that of the
  outline on the page.

`typeslides-render` pins these in `slide/drawer_tests/diagram_whole.rs`.
