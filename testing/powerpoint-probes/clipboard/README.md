# Clipboard probe

Reads what PowerPoint writes to the macOS general pasteboard when it copies shapes, a table and
slides, and what it takes back when it pastes one of those types alone. `typeslides-pptx`'s
`clipboard` module and `typeslides-doc`'s `import_clip` follow these readings, and the clips
under `clips/` are their test inputs.

```bash
cargo build -p typeslides-cli
swiftc -O -o target/probes/screen-windows testing/powerpoint-probes/screen-windows.swift
testing/powerpoint-probes/clipboard/run.sh <out> [copy] [paste]
```

`run.sh` builds the deck (`make_deck.py`: `testing/decks/quarterly` with a `links` slide, two
text boxes and a connector glued to both and a group holding the same three, and an empty
`paste` slide), compiles `pasteboard.swift` (dump, save, restore and write the general
pasteboard) and runs `probe.py`, which saves the person's clipboard first and restores it last.

- `copy` copies each case through AppleScript (`copy shape` for a shape, `copy object` for a
  slide; PowerPoint stays hidden) and dumps every type of the pasteboard into
  `<out>/copies/<case>/`.
- `paste` writes one type of one case alone, opens a fresh copy of the deck, pastes into the
  view on the `paste` slide (`paste object`), saves, and keeps the deck under `<out>/pastes/`;
  `pastes.jsonl` records the shapes and slides each paste added.

Each deck is opened under the PowerPoint lock, one deck per hold. `sorter_deck.py` writes a copy
of a deck PowerPoint opens in slide sorter view, for the slide readings below.

## What PowerPoint 16.114 writes (build 16.114.26101123)

| Copied | Types, in pasteboard order |
| --- | --- |
| a shape, a group, a picture, a video, an audio, a chart, a SmartArt, a connector | `com.microsoft.PowerPoint-12.0-Internal-Shapes`, `-Internal-Theme`, `-Internal-Color-Scheme` (8 bytes each), `com.microsoft.Object-Descriptor`, `com.microsoft.Art--GVML-ClipFormat`, `com.microsoft.image-svg-xml` (not for a picture, video or audio), `public.png`, `com.adobe.pdf`, `public.tiff`, `com.microsoft.ole.source.<pid>.<address>` (0 bytes), `com.microsoft.DataObject` (16 bytes), `com.microsoft.appbundleid` |
| a table | as a shape, with `com.microsoft.Art--Table-ClipFormat` in place of the GVML type, and `public.html`, `com.apple.webarchive`, `com.apple.flat-rtfd`, `public.rtf`, `public.utf16-external-plain-text`, `public.utf8-plain-text` |
| a slide | `com.adobe.pdf`, `public.png`, `public.jpeg`, `com.compuserve.gif`, `com.microsoft.PowerPoint-12.0-Internal-Slides`, `com.microsoft.PowerPoint-14.0-Slides-Package`, `org.chromium.web-custom-data`, `org.mozilla.custom-clipdata`, the `ole.source` marker, `DataObject`, `appbundleid` |

- The GVML type is an OPC package: `clipboard/drawings/drawing1.xml` (root `a:graphic`, its
  `a:graphicData` a `lc:lockedCanvas` of DrawingML elements mirroring the presentation ones),
  the source's colors and fonts (`clipboard/theme/theme1.xml`, root `a:clipboardTheme`), and the
  parts the elements refer to (`clipboard/media/`, `clipboard/charts/` with their embedded
  workbooks, `clipboard/diagrams/`). A shape's text is an `a:txSp` laid in the shape's
  rectangle (`a:useSpRect`), its list style the effective one written out in full.
- A placeholder is written without `p:ph`, with the position and size it inherits. A video or
  an audio is written as its poster picture with `hlinkClick action="ppaction://media"` and an
  empty `r:id`: the media is not in the clip. A slide jump keeps
  `action="ppaction://hlinksldjump?num=<n>"` with an empty `r:id`. Glue to a shape the clip does
  not hold keeps the shape's number.
- The table type is the same package with `a:graphicData` holding `a:tbl` alone, no frame.
- The slides package is a whole presentation whose main part is `clipboard/presentation.xml`
  (content type `application/vnd.ms-powerpoint.presentation.macroEnabled.main+xml`,
  `firstSlideNum` the copied slide's number) with the slide's layout, master and theme.
- The Chromium and Firefox types hold JSON under the key `ppt/slides` whose `data` is the slides
  package in base64, byte for byte (`isDataCompressed` false).
- The SVG type was 0 bytes in one dump and 987 in the next of the same shape: PowerPoint makes it
  when asked.

## What PowerPoint 16.114 takes back, one type alone

| Type | Pasted |
| --- | --- |
| GVML | the elements, centred on the slide: `p:nvPr` empty, the text body as written, numbers renumbered, an `a16:creationId` added, names in PowerPoint's default form for the UI language renumbered (`그림 1`, `차트 1`, `그룹 1`) and other names kept; glue to a shape not in the clip left out, glue inside it kept; a group's box fitted to its members; a placeholder as a plain text box; a video or audio as a picture |
| table | a table frame at the slide layout's body position, rows laid out again |
| HTML, web archive, RTFD, RTF, plain text | a text shape |
| PNG, PDF, TIFF, SVG, JPEG, GIF | a picture |
| Object-Descriptor, appbundleid | nothing |
| slides package, the Chromium or Firefox JSON, all of them with the picture types or an `ole.source` marker | nothing, in the normal view and in the slide sorter view, by `paste object` and by Cmd-V; a slide PowerPoint copied itself pastes as a slide in both views |

`clips/pasted/` keeps the slide each GVML and table paste made, with its relationships.

## What the builder takes

| Type | Taken | Why |
| --- | --- | --- |
| `com.microsoft.PowerPoint-14.0-Slides-Package` | as slides | the copied slides whole |
| `com.microsoft.Art--GVML-ClipFormat` | as shapes | the copied shapes, with their pictures, charts and diagrams |
| `com.microsoft.Art--Table-ClipFormat` | as a table | the copied table whole |
| `ppt/slides` (the JSON of the Chromium and Firefox types) | as slides | what a browser hands a page; the same package |
| PNG, PDF, TIFF, SVG, JPEG, GIF | no | a picture of what was copied, not its content; pasting a picture file is the editor's picture paste |
| HTML, web archive, RTFD, RTF, plain text | no | the table's text without its structure |
| `Internal-Shapes`, `Internal-Theme`, `Internal-Color-Scheme`, `Internal-Slides`, `DataObject`, `ole.source` | no | addresses inside the copying PowerPoint process |
| `Object-Descriptor`, `appbundleid` | no | name the source program, hold no content |

## Clips

`clips/drawing/<case>.zip` (GVML), `clips/table/table.zip`, `clips/slides/<case>.zip` (slides
package), `clips/web/links.json` (the Chromium type's JSON) and `clips/pasted/<case>.xml` with
`<case>.xml.rels` (the slide PowerPoint made of the case's GVML or table clip pasted alone).
