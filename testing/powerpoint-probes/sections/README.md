# Sections probe

Which slides PowerPoint puts into which section when a presentation's section list does not name every slide once in
the order of the slide list, and what it writes after a save: what `typeslides-pptx` does with such a list
(`sections.rs`).

```bash
python3 -I make_decks.py <dir>
```

Each deck has eight slides that state their number (`no-slide` has none). The decks differ in the slide list and the
section list alone; `make_decks.py` states both for each case. `mixed-0` to `mixed-11` are put together by
chance, the same in every run. Each deck is opened in PowerPoint, one for each hold of the PowerPoint lock, and saved as
a copy that is read.

## Results

PowerPoint 16.114 for Mac, Korean interface, 2026-12-27. No slide is ever lost, and the order of the slide list stands.
The names and identifiers of the sections are kept.

- A section begins at the first slide of the slide list it names. Every slide after it that begins no other section
  stands in it too, whether the list names that slide in a section already begun (`order-*`) or in none (`stray-*`).
- A first slide no section names begins the first section of the list (`stray-first`, `mixed-0`).
- The sections follow each other in the order they begin (`order-sections`, `order-reversed`, `mixed-7`).
- An entry that names no slide is left out without a word (`unknown-entry`); a section left without a slide stays
  (`unknown-alone`).
- A section without a slide stays before the section after it in the list (`empty-first`, `empty-middle`, `mixed-6`,
  `mixed-8`, `empty-between-turned`), or last when no section after it holds a slide (`empty-last`, `mixed-10`,
  `mixed-11`).
- When no section names a slide, all slides stand in the first one (`empty-all`, `empty-one`).
- When a slide is named twice, in two sections or in one (`twice-*`), PowerPoint asks to repair the presentation, says
  that it removed content it could not read, and takes all sections out.
- When the slide list names one slide part twice (`part-twice`), PowerPoint asks to repair and says the same. The second
  entry keeps its identifier and its place as an empty slide, and stands in the section of the slide before it.
- When two slides have one identifier (`id-twice`), PowerPoint asks to repair and says the same. Both slides stay with
  their content; the second one takes a new identifier and stands in the section of the slide before it.
