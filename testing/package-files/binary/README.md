# Binary presentations

Apache POI's `test-data/slideshow` decks (commit `062f4c8acbe1fc631efeff226eebe5eb5fed95de`,
Apache-2.0) that `crates/typeslides-pptx/tests/binary.rs` reads:

| Deck | What it carries |
| --- | --- |
| `bullets.ppt`, `text_shapes.ppt` | placeholders, bullets, text boxes |
| `headers_footers.ppt` | the date, footer and slide number of the slide settings, one slide with its own |
| `backgrounds.ppt` | slide backgrounds: solid, gradient, picture, pattern |
| `54880_chinese.ppt` | Japanese text, a character outside the Basic Multilingual Plane |
| `ppt_with_png.ppt`, `slide_master.ppt` | a PNG of the blip store; several masters |
| `numbers.ppt`, `with_textbox.ppt` | automatic numbering of the PowerPoint 2000 tag, a bullet in the text's font |
| `Single_Coloured_Page_With_Fonts_and_Alignments.ppt` | a title slide: centred title and subtitle over the title layout's styles |
| `Password_Protected-hello.ppt` | RC4 CryptoAPI encryption, password `hello` |
| `ppt_with_png_encrypted.ppt` | the same with a picture, password `password` |
| `57272_corrupted_usereditatom.ppt` | a `Current User` stream that names no user edit, which PowerPoint refuses |

Decks PowerPoint for Mac 16.114 saved in the older format, all but `copies.ppt` without the copies
newer versions put beside their shapes. `testing/powerpoint-probes/binary-ppt/make_decks.py` writes the
ones of tables, marks, objects, shows and copies; those of transitions and animations state their
effects as the probes `transitions`, `animation-xml`, `layout-text` and `time-dials` do:

| Deck | What it carries |
| --- | --- |
| `tables.ppt` | tables: cells merged both ways, borders of their own, a table style, texts in cells |
| `marks.ppt`, `marks-in-outline.ppt` | numbers of every scheme, pictures and characters before the paragraphs of a slide master, of placeholders and of a text box; in the second the texts of the placeholders stand in the outline (`outline_texts.py` of the probe) |
| `number-fonts.ppt` | `marks.ppt` with the bullets of the body text left in the text's font and each number given one of three fonts of its own (`number_fonts.py` of the probe) |
| `settings.ppt` | names of slides, the views with their guides and grid, what is printed, locks and black and white modes of shapes, headers and footers of masters, tags, and what is said about the file |
| `page-names.ppt` | a name on every slide, notes page and master (`page_names.py` of the probe) |
| `transitions.ppt` | every slide transition in every direction, with a sound, by a click and after a time |
| `builds.ppt` | texts that appear a paragraph at a time, by every level, in reverse and with their shape |
| `emphases.ppt` | the emphasis effects |
| `older-effects.ppt`, `older-moves.ppt`, `older-texts.ppt` | pages without a timeline whose shapes state their animation the way versions before PowerPoint 2002 do: every effect in every direction, every way to start, to build a text and to end (`older_animations.py` of the probe) |
| `targets.ppt` | effects on a shape, its background, its text and a range of it, on a group and a picture; sounds of effects |
| `objects.ppt` | embedded objects shown by their picture and as an icon, and a linked one |
| `shows.ppt` | comments of two authors, custom shows, a kiosk show of some slides, a hidden slide, actions on a click and on the pointer |
| `window.ppt` | a show in a window with its scroll bar, of a custom show, without narration and animation |
| `copies.ppt` | texts of placeholders and of text boxes with the newer copies beside them, each with a part of 14.5 points, which the older format rounds: empty paragraphs first, inside and last, spacings, bullets, levels |

`powerpoint/` holds PowerPoint for Mac 16.114's own conversion of each of the first ten decks and of
the decks it saved (opened and saved as a PPTX): what the conversion is compared with. The name of
the person who saved a file is taken out of it (`testing/powerpoint-probes/binary-ppt/clean.py`).
