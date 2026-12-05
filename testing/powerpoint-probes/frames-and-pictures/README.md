# Frames and pictures probe

Settles how PowerPoint for macOS draws and saves: a transform inside a picture's `a:blip`, SVG
pictures' filter primitives and text, EMF+ indexed bitmaps, JPEGs of every coding process
`cjpeg` writes, graphic frames of content no reader knows, locked canvases and 3D models.

```bash
REFERENCE=<built reference binary> ./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` writes the decks over the masters of `testing/fixtures/vector-metafile.pptx` as
commit `f2cc0b84deaabf1144b6834ca70392c7f9a88b5e` holds it (its docstring lists every case; it
needs libjpeg-turbo 3's `cjpeg` and Pillow; `read.py` needs PyMuPDF for the filter decks' rasters). `run.sh` has PowerPoint draw each deck through
`testing/reference render`, export the JPEG deck twice through `reference export` (PowerPoint
does not draw one of its pictures the same way on every export, so `render` refuses it), and save
copies of `transform-effect.pptx`, `blip-xfrm.pptx` and `model3d.pptx`, one deck per lock hold.
`read.py` writes `readings.json`: each case's colours, the blip transform decks' pixel
differences, the pictures PowerPoint embedded for the JPEG deck, and what the saved copies hold.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6; one run, 846 s in PowerPoint (with
other agents' decks queued on the same lock).

| Case | What PowerPoint did |
| --- | --- |
| `a:xfrm` in `a:blip` | Drew the five pictures pixel for pixel as the deck without the transforms (0 pixels differ on each slide), and dropped every such `a:xfrm` when it saved, from `transform-effect.pptx` (four) and from the coded deck alike. The element stays an opaque fragment. |
| SVG filters | Applied every primitive: blur, turbulence, diffuse and specular lighting, displacement map, convolution, tile, and primitives in two colour spaces; the magenta PNG fallback was never drawn. It embeds every SVG picture in the PDF as a 300 dpi raster, filtered or not, text included (no font is embedded): the picture's box on a 300 dpi grid from the slide's origin, widened to whole pixels, so boxes of 600 by 450, 333 by 251, 100 by 77 and 601 by 450 px at 180, 120 became 1876 by 1407, 1042 by 785, 313 by 241 and 1879 by 1407 pixels. Its own drawing keeps the picture as vectors: a group holding the plain and the text picture, saved as a PNG picture (`save as picture`, 2062 by 1549 for the 600 by 450 px box, 330 dpi), has rectangle and glyph edges one pixel wide, where a 300 dpi raster drawn at 330 dpi would spread them over two. |
| SVG filter primitives (`svg-filters`, read from the 300 dpi raster its PDF embeds, PyMuPDF) | Diffuse lighting of a flat surface from a point light follows the SVG definition (light heights 40 and 80, within 0.4 levels). Specular lighting does not: on a flat surface under a red point light the alpha is `1.5 * specularConstant * (N.H)^(1.5 * specularExponent)` in linear light for exponents 5, 20 and 40, constants 0.5 and 1, light heights 40, 80 and 160 and surface scales 5 and 20 (the logarithm within 0.02), and the alpha written is that value in sRGB; in sRGB it is the same law without the conversion; the colour is straight. A lighting of the source's own alpha lights only the box of what the group drew, past it the region stays transparent; a blurred alpha is lit across the region. A highlight merged over its picture in linearRGB is within 2.7 levels of an sRGB composite and 11.6 of a linear one. A displacement by a one-colour flood moves by the map at 8-bit levels (#C08040 in linearRGB, 134 of 255, at scale 30: stripes 0.765 units over); at flood opacity 0.25 and 0.5 the move is two levels shorter, at 0.75 and 1 it is not, at 0.5 in sRGB one level; white and black at 0.5 move by 1 and 0. Fractal noise alone matches (no pixel over 32 levels). A flood subregion from 234.875 px holds pixels from 235 and a tile repeats every 379, 131 and 375 pixels for cells from 190.81, 94.25 and 234.875 px: a subregion holds the pixels whose top left corner lies inside it. |
| SVG maps and blurs (`svg-maps`, `svg`) | An edge displaced at scale 200 (one map level is 7.4 raster pixels) by floods of #C080 and #9080 at opacities 0.15 to 0.85, in both colour spaces, landed where a map held as an 8-bit sRGB pixel premultiplied (each channel the nearest level to the level times the alpha, the alpha the nearest level, divided back to the nearest level) and read in linearRGB at the level below its linear value puts it, on 44 of 44 slides: #C0 at 0.5 is 191 in sRGB and 132 in linearRGB, at 0.4 193 and 135. A flood moved by an offset of 32.1 to 32.9 raster pixels covers the pixels its moved rectangle touches (10 of 10 edges). Fractal noise matches channel by channel (red, green, alpha each within a level on average). A 6 unit blur at 9.375 raster pixels a unit fits a Gaussian of 56.4 pixels (56.25 stated); the specification's three boxes give 53. Edges blurred by 48, 75, 100, 150 and 200 raster pixels (`svg-blurs`) fit Gaussians of 47.9, 74.8, 99.9, 149.0 and 200.1 pixels within 0.4 levels: PowerPoint stays Gaussian at every deviation. Lighting of a blurred height steps between the levels a Sobel sum of 8-bit alphas gives (186, 168, 149, 130). |
| SVG text | A missing family, no family and `sans-serif` drew Arial (0 pixels differ from the same text in Arial), `serif` drew Times New Roman (0), `monospace` Courier New (0, and `Courier` drew the same), `cursive` Comic Sans MS (0), `fantasy` Gabriola (0), and `NoSuchFace, Calibri` drew Calibri. `system-ui` is passed over: alone it drew Arial, and `system-ui, Calibri` drew Calibri (0 pixels differ from `NoSuchFace, Calibri`). `readings.json` (`svg_generic_faces`) holds each generic family against the faces it could stand for. |
| EMF+ indexed bitmaps | Ignored the bitmap's palette (all magenta in `emf-palette`, never drawn) and drew the indices through a fixed palette: 1 bit black and white; 4 and 8 bits the 16 system colours (000000, 800000, 008000, 808000, 000080, 800080, 008080, 808080, C0C0C0, FF0000, 00FF00, FFFF00, 0000FF, FF00FF, 00FFFF, FFFFFF); 8 bits then 24 transparent entries (16 to 39; a red rectangle behind shows through) and the 6 x 6 x 6 cube of 0x33 steps, red changing slowest. Palette style flags and a short palette change nothing. |
| JPEG | Re-encoded every picture into its PDF as an 8-bit baseline JPEG. Baseline, progressive, arithmetic and progressive arithmetic drew the picture (largest channel difference from the source 7), 12-bit 4, 12-bit lossless 5. 8-bit lossless drew near black: 1148 black pixels of 4096 in this run, 4017 in an earlier session, and an earlier reference run's two exports differed on that page. |
| Unknown content | A frame of unknown content chosen to draw, bare or in an `mc:Choice` requiring `a14`, stopped PowerPoint at a repair prompt. An `mc:Choice` requiring an unknown namespace drew its `mc:Fallback` picture. |
| Locked canvas | Drew the canvas, the box around its elements laid on the frame: rectangles at 100, 100 (200 by 150) and 400, 300 (150 by 100) in a 600 by 450 px frame at 180, 120 were drawn at 180, 121 to 446, 344 and 580, 421 to 779, 570; doubling the canvas group's child extent drew the same. |
| 3D model | Drew its own render of the model, neither the stored raster (green) nor the fallback picture (magenta); the probe's cube is not visible in that render. Its save replaced both stored pictures with its render. A deck whose `am3d:scale` children are `a:sx` rather than `am3d:sx` asked to be repaired. |

## What reads it

- `typecore-emf` (`src/emfplus.rs`) draws an indexed bitmap through the fixed palette.
- `typecore-raster`, `typecore-svg` and `typecore-image` (`src/svg/filter.rs`) draw and
  write every filter primitive. `typecore-pdf` writes every `asvg:svgBlip` picture as the 300 dpi
  raster `typecore-raster` (`src/print.rs`) draws of the part that shows on the page; a PNG
  draws the picture's items at its own resolution. `src/filter/lighting.rs` draws specular
  lighting by the law above and reads heights at 8-bit levels, `src/filter/mod.rs` lights a
  source within what was drawn and cuts subregions as read, `src/filter/blur.rs` blurs an SVG picture by a Gaussian kernel up to 64 px and by Deriche's recursive Gaussian (within 0.04 levels of it) past that,
  `src/filter/ops.rs` displaces by the map as PowerPoint holds it, and `typecore-image` composites
  and merges in sRGB and marks its filters `FilterKind::SvgPicture`. Against the rasters (pixels
  differing by more than 32 levels, of 2639532 in the box): blur, turbulence, two spaces,
  fractal noise and every one-colour displacement 0 (mean 0.01 levels); specular lighting
  13550 (mean 2.2 levels; a blurred height's level steps fall a pixel apart from PowerPoint's,
  which the JPEG raster does not let a reading place exactly), tile 7528 and 20216 for 7 by 7
  unit cells, displacement by fractal noise 60303. A flood moved by a fraction of a pixel inside
  a tile and the turbulence displacement remain a pixel apart.
- `typeslides-render` (`src/svg_fonts.rs`) resolves an SVG picture's families as above, the
  generic families included;
  `src/canvas.rs` draws a locked canvas; `src/frame_shapes.rs` and `src/slide/tree.rs` draw a
  frame of unknown content from its stored picture and report it as approximated.
- `typecore-image` (`src/jpeg/`) decodes arithmetic coded, 12-bit and lossless JPEGs. It
  decodes an 8-bit lossless JPEG as the picture it holds, since PowerPoint's rendering of one is
  not reproducible. Lossless arithmetic coding and hierarchical frames are refused: `cjpeg` writes
  neither, and PowerPoint was not measured with them.
