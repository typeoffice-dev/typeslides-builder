# testing/fixtures/embedded-fonts

Decks PowerPoint saved with its fonts embedded, for the tests that read what it writes.

`powerpoint-stix-used.pptx` is the `sys-stix-used` deck of
`testing/powerpoint-probes/embedded-fonts` (text in STIX Two Text, regular and bold), saved by
PowerPoint 16.114 for Mac from its File menu with 「사용된 문자만 포함」: four parts, an Embedded
OpenType container of version 0x00020002 each, MicroType Express compressed and flagged as a
subset (flags 0x5). macOS's STIX Two Text is a variable face, so the regular and bold slots hold
the same part, and the italic file gives the italic slots. The core properties' last author is
written as `TypeSlides`; nothing else was changed. STIX Two Text is under the SIL Open Font
License 1.1 (`LICENSE-STIX.txt`), which allows the subset to travel embedded in a document.

`powerpoint-crimson-styles-used.pptx` (text in Crimson Text in its four styles) and
`powerpoint-gowun-used.pptx` (Hangul and Latin in Gowun Dodum) are the probe's
`crimson-styles-used` and `gowun-used` decks saved the same way, with both faces installed before
PowerPoint started: four compressed subsets of Crimson Text, and one of Gowun Dodum under
`charset="-127"`. Both faces are under the SIL Open Font License 1.1 (`LICENSE-CrimsonText.txt`,
`LICENSE-GowunDodum.txt`); the core properties' last author is written as `TypeSlides`.
