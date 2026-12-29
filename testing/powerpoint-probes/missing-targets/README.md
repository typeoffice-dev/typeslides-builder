# Missing targets probe

What PowerPoint does with a package in which an element names a part that is not there, or a
relationship its part does not hold: a sound, a video, a chart, its workbook, the parts of a
SmartArt, ink, the file of a font, tags. `typeslides-pptx` reads such a package by
`disassemble/lost_parts.rs`.

```bash
python3 -I make_decks.py <dir>
```

`cases.tsv` lists the cases, each with the deck of this repository it is made of and the part it
loses. `mt-<case>.pptx` lacks the part, `mr-<case>.pptx` holds it and lacks the relationships that
lead to it, and `mc-<deck>.pptx` is the deck as it is. The deck of `effect-sound` is given an effect
with a sound first (`effect-sound.xml`). Each copy is opened in PowerPoint, one for each hold of the
PowerPoint lock, the question whether to repair is answered with yes, and what stands open is saved
as a copy that is read.

## Results

PowerPoint 16.114 for Mac, Korean interface, 2026-12-29 and 2026-12-30. Where it asks to repair and
opens the deck it says that it removed content it could not read. The decks as they are open without
a question.

| The part is missing | PowerPoint | What the deck holds then |
| --- | --- | --- |
| `sound`, `video`, `chart`, `extended-chart`, `workbook`, `tags-slide` | asks to repair | The whole slide that holds the loss is an empty slide on the first slide layout. The other slides are unchanged |
| `click-sound` | asks to repair | The slide without the `a:snd` of the link |
| `transition-sound` | asks to repair | The slide and its transition without the `p:sndAc` |
| `effect-sound` | asks to repair | The slide without its `p:timing` |
| `ink` | asks to repair | The slide with a content part whose ink is empty, and a fallback picture |
| `ink-p14` | opens | The slide without the content part |
| `diagram-data` | asks to repair | Nothing: PowerPoint ends unexpectedly while it repairs |
| `diagram-layout`, `diagram-style`, `diagram-colors` | opens | The data model names definitions PowerPoint does not know. It takes its default one for the one that is missing and makes the drawing anew |
| `diagram-own-layout` | opens | The data model names definitions PowerPoint ships. It takes its own and the SmartArt looks as before. The same without the relationship too, and without all three definitions |
| `font-regular`, `font-bold`, `tags-presentation` | asks to repair | Nothing: PowerPoint says that it cannot read the file |
| `tags-layout` | asks to repair | The slide layout without its shapes and its name. The slide that followed it follows a new empty slide layout |
| `tags-master` | asks to repair | The master without its tags and its graphic frame. The slide follows an empty slide layout of a second, empty master |

| The relationship is missing | PowerPoint | What the deck holds then |
| --- | --- | --- |
| `sound`, `video`, `chart`, `workbook`, `tags-slide` | asks to repair | As without the part |
| `click-sound`, `transition-sound` | asks to repair | As without the part |
| `ink` | opens | The slide without the content part |
| `font-regular` | asks to repair | Nothing: PowerPoint says that it cannot read the file |

A definition put in under the name the data model gives (the `uniqueId` of another layout) takes the
place of PowerPoint's own, and the SmartArt loses its look: a package without a definition is
written without it.

What `typeslides import` reads of a copy and `typeslides export` writes again opens without a
question. Opened were `sound`, `video`, `click-sound`, `transition-sound`, `effect-sound`, `chart`,
`extended-chart`, `workbook`, `ink`, `ink-p14`, `diagram-layout`, `diagram-style`, `font-regular` and
`tags-slide` without the part, `sound`, `video`, `chart` and `diagram-colors` without the
relationship, and the SmartArt of `diagram-own-layout` without its three definitions.
