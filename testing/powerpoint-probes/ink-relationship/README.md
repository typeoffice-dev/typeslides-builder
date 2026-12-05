# Ink relationship probe

Settles whether PowerPoint for macOS draws an ink content part related to its InkML file by the
`inkXml` relationship type (`http://schemas.microsoft.com/office/2011/relationships/inkXml`), which
SlideGlance 1's probe deck `testing/corpus/decks/first-product/ink-inkxml-rel.pptx` uses, against the
custom XML relationship type MS-ODRAWXML 2.1.4 gives an ink part.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` copies the corpus deck twice, `ink-inkxml.pptx` as it is and `ink-customxml.pptx`
with only the slide's relationship type changed to custom XML; both relate `ppt/ink/ink1.xml`, whose
content type is `application/inkml+xml`. `run.sh` has PowerPoint draw both through
`testing/reference render`, and `read.py` counts the inked pixels (a channel under 240) of each
96 dpi PNG, on the slide and inside the content part's frame.

No published schema lists the `inkXml` type: the Open XML SDK's part data under
TypeCORE's `testing/schemas/open-xml-sdk/parts` relate a slide's InkML only as a custom XML part, and no deck
under `testing/` but the SlideGlance 1 probe uses it (the other ink decks, PowerPoint's included,
use custom XML).

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1, PNGs by pdftocairo 25.12.0; 16 s in
PowerPoint (an earlier run gave the same counts).

| Deck | Relationship type | Inked pixels | In the frame |
| --- | --- | --- | --- |
| `ink-inkxml` | `inkXml` | 0 | 0 |
| `ink-customxml` | custom XML | 1785 | 1736 |

PowerPoint keeps a part related by `inkXml` and draws it as nothing. The model reads such a
relationship as `RelKind::InkXml` and writes it back with its type, the TSX writes its target as
`inkXml:` before the file's path, and `typeslides-render` draws only ink related as custom XML.
`a_content_part_related_by_ink_xml_draws_nothing_and_says_nothing`
(`crates/typeslides-render/src/ink/tests.rs`),
`an_ink_xml_relationship_keeps_its_type_and_custom_xml_ink_keeps_its_own`
(`crates/typeslides-pptx/tests/deck_parts.rs`) and
`an_ink_xml_relationship_comes_back_from_tsx_as_it_was` (`crates/typeslides-doc/tests/tsx_deck/preserved_and_geometry.rs`)
pin this.
