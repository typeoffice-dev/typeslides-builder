# Deck files probe

Settles what PowerPoint for macOS does with the two deck files the model writes without a corpus
deck holding either: the presentation's smart tags (`p:smartTags`, relationship
`http://schemas.microsoft.com/office/2006/relationships/smartTags`, content type
`application/vnd.ms-powerpoint.smartTags`) and theme variants (`thm15:themeVariantLst`, in the theme
variant manager part `themeVariants/themeVariantManager.xml` related from the package root by
`http://schemas.microsoft.com/office/2011/relationships/themeVariants`, content type
`application/vnd.ms-office.themeVariantManager+xml`, each variant an office document relationship
from the manager to an `a:themeManager` part, content type
`application/vnd.openxmlformats-officedocument.themeManager+xml`). The relationship types, part
names and content types are the ones PowerPoint's own themes use (`Office Themes/*.thmx` in the
application bundle, for instance `Wisp.thmx`).

```bash
TYPESLIDES_CLI=<path to typeslides> ./run.sh <readings.json>
```

`testing/decks/deck-files` is the deck, written in TSX: `Presentation`'s `smartTags.rId` names
`smartTags/smartTags1.bin`, and its `ThemeVariantList` child holds two of Wisp's variants whose `rId`s
name `theme/themeManager1.xml` and `theme/themeManager2.xml`. The smart tags file is a SmartTagStore11Container without its record header, as
MS-OI29500 2.1.1111 describes the part (MS-PPT 2.11.28, MS-OSHARED 2.3.4): one smart tag type,
`urn:schemas-microsoft-com:office:smarttags#date`, and one property bag, which the shape's run names
with `smtId="1"`. The strings are written without a terminator, as LibreOffice's `MSOPBString` reads
and writes them.

`run.sh` exports the deck with `typeslides export` and writes three copies of it: `deck-files-empty`, whose
smart tags file is an empty store (no bag, no type), `deck-files-raw`, whose smart tags file is four
bytes that are no store, and `deck-files-nostore`, without the smart tags element, relationship and
part, its run still naming `smtId="1"`. Under the lock `$TYPESLIDES_POWERPOINT_LOCK` it opens each package through `../open`, saves a copy
of each through `../diagram-cache/save_copy.applescript` and opens each copy, all from a job folder
inside PowerPoint's container, never touching another presentation. `read.py` writes, for every
package, the open result, the smart tags, theme variant manager and theme manager parts, the
relationships to them, the elements naming them and whether each `r:id` resolves in its own part's
relationships, every `a:rPr@smtId` and every `thm15:themeFamily`, into `readings.json`.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1; 175 s in PowerPoint for the four cases,
lock waits included.
Every saved copy reads `Microsoft Macintosh PowerPoint` in `docProps/app.xml`.

| Package | Opened | Smart tags after the save | Theme variants after the save |
| --- | --- | --- | --- |
| `deck-files` | ok | dropped | dropped |
| `deck-files-empty` | ok | dropped | dropped |
| `deck-files-raw` | ok | dropped | dropped |
| `deck-files-nostore` | ok | `smtId` dropped | dropped |
| each saved copy | ok | | |

- Smart tags: PowerPoint opens every package without asking to repair, whatever the file holds, and
  its save writes no `p:smartTags`, no smart tags relationship, no `ppt/smartTags/` part and no
  `smtId` on the run. The run loses its `smtId` in `deck-files-nostore` as well, where no store was
  ever read, so the drop does not depend on the package: PowerPoint for Mac keeps no smart tags.
  A deck that PowerPoint
  saved never carries them; the model keeps them for packages other producers write.
- Theme variants: PowerPoint opens every package without asking to repair, and its save writes no
  theme variants relationship, no `themeVariants/` part and neither theme manager part.
- Read once by hand, not by `run.sh` (the same PowerPoint, under the lock, from a job folder):
  PowerPoint writes no theme variants in a presentation of its own either. A new presentation with
  `Wisp.thmx` applied (`make new presentation`, then `apply template` with the theme's path) and
  saved as a .pptx holds no theme variants relationship, no theme variant manager and no theme
  manager part; its `ppt/theme/theme1.xml` names the theme and the variant applied only in the
  theme's extension list, as
  `<a:ext uri="{05A4C25C-085E-4340-85A3-A5531E510DB2}"><thm15:themeFamily name="Wisp" id="{7CB32D59-10C0-40DD-B7BD-2E94284A981C}" vid="{24B1A44C-C006-48B2-A4D7-E5549B3D8CD4}"/></a:ext>`.
  The same presentation saved as a theme (`save as Open XML theme`) holds no `themeVariants/` part.
  PowerPoint's own theme manager forms (one variant related to the deck's theme, and every
  `themeVariants/` part of `Wisp.thmx` beside it) added to that .pptx open without a repair prompt
  and are dropped by the save in the same way. The theme variant manager is a form only the themes
  in the application bundle carry; the model writes and reads it for packages that carry it.

`testing/powerpoint-open` opens the deck's export with the authored decks (its README).
