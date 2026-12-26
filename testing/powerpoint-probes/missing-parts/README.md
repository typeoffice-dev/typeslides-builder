# Missing parts probe

What PowerPoint's repair keeps of a package that lacks a slide layout, a slide, a slide master or a
part beside them, or that is cut off: what `typeslides-pptx` does with such a package
(`repair.rs`, `repair_layers.rs`, `repair_missing.rs`).

```bash
typeslides export base base.pptx
python3 -I make_decks.py base.pptx <dir>
```

`base` holds two masters with two slide layouts each and five slides: 1 and 4 follow the first
master's first slide layout, 2 its second one, 3 the second master's first one and 5 its second
one; 2 and 4 have notes. `make_decks.py` writes one copy for each case. Each copy is opened in
PowerPoint, one for each hold of the PowerPoint lock, the question whether to repair is answered
with yes, and what stands open is saved as a copy that is read.

## Results

PowerPoint 16.114 for Mac, Korean interface, 2026-12-26. `clean` opens without a question. For
every case below PowerPoint asks to repair and then says that it removed content it could not read.
A new slide layout has the type `tx`.

| Case | What the repaired deck holds |
| --- | --- |
| `layout-gone` | The slide layout stands again at its place in the master's list, with the title, the text, the date, the footer and the slide number. The slide that followed it follows a new slide layout without a shape, last in the list |
| `layouts-gone` | Both stand again. All slides that followed either share one new slide layout without a shape |
| `layout-no-rel`, `layout-unnamed` | Slide 2 keeps its content and follows a new slide layout without a shape, last in the first master's list |
| `layout-no-rel4` | The same for slide 4, which stands behind a slide of the second master: its new slide layout is the first master's |
| `layout-unlisted` | The same; one more slide layout without a shape, which no slide follows, stands before it |
| `slide-gone`, `slides-gone` | As many slides as before, with their ids. Each one lost is an empty slide on the first slide layout of the first master: that slide layout's title and text without the slide number, named in the interface language. Its notes are lost |
| `slide4-gone` | The same: the slide before it follows the second master, the empty slide the first one |
| `master-gone` | The master stands again as PowerPoint's default one with the Office theme. Its slide layouts are lost, and its slides share one new slide layout without a shape. The other master is unchanged |
| `master-gone-43` | The same on slides of 4 by 3: the places and widths of the default master are three quarters of those of 13.33 inches, its heights and font sizes are the same |
| `master2-gone` | The second master stands again as the default one without a slide layout. Its slides share one new slide layout without a shape, last in the first master's list |
| `masters-gone` | Both stand again as default ones. All slides share one new slide layout without a shape, the first master's |
| `master-no-rel` | As in `master-gone`. Three empty masters no slide follows stand behind the two |
| `slide-no-rel` | As in `slide-gone` |
| `notes-master-gone` | The notes master stands again as the default one. The notes of the slides are kept |
| `notes-gone` | The slide keeps its content without notes. The other notes are kept |
| `cut-before-slides` | Five empty slides as in `slide-gone` |
| `cut-in-layouts` | Both masters stand again as default ones, each with its two slide layouts made again as in `layout-gone`. All slides keep their content and share one new slide layout without a shape, last in the first master's list; two more, which no slide follows, stand before it |
| `cut-before-masters` | As in `masters-gone`, and the notes are lost |
| `cut-in-slide4` | Slides 4 and 5 are empty slides as in `slide-gone`; one slide layout without a shape, which no slide follows, stands last in the first master's list |
