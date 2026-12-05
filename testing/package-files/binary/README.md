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

`powerpoint/` holds PowerPoint for Mac 16.114's own conversion of each of the first ten decks
(opened and saved as a PPTX): what the conversion is compared with.
