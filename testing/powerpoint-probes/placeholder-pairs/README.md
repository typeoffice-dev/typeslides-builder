# Placeholder pairs probe

Which placeholder of the layout, and which of the master, a slide's placeholder takes after.

```bash
python3 -I make_decks.py <dir> [<case>...]
```

Without a case all of them are written. A deck is made of
`testing/package-files/binary/powerpoint/backgrounds.pptx` with its slides replaced. Each slide holds one
placeholder, and its words say which layout, type and `idx` it has (`last` stands for 4294967295). The
placeholders of the layouts and the master have fills and word colours of their own.

| Case | Decks | What they hold |
| --- | --- | --- |
| `pairs` | `pairs` | Every type and several `idx` over layouts whose placeholders differ in type and index |
| `placed` | `placed`, `placed-no-master` | Layouts with several placeholders of one index in different orders, and none of the slide's; with and without the added master placeholders |
| `orphans` | `orphans`, `orphans-plain` | Placeholders with a box of their own and no pair (`idx` 7, 4294967295 and none), and pairs of another type, under master text styles and a default text style that each have a look; the master's added placeholders with or without list styles |
| `last` | `last`, `last-no-dates` | `idx="4294967295"` with and without a box, over a master whose only placeholders are the added ones; `last-no-dates` has a title and a body alone. Also pairs whose layout placeholder states nothing |
| `bodiless` | `bodiless-layout`, `bodiless-master` | A title, a body and a date on a layout whose placeholders have a text body and on one whose have none (`p:txBody` left out), each without and with a box of the slide's own; the master's have one in the first deck and none in the second |

## Results (PowerPoint 16.114 for Mac, 2026-12-30)

Read from the PDF PowerPoint exports and from the file it saves again. PowerPoint's interface was Korean.

### The pair

- The pair is the layout's first placeholder, in document order, with the same `idx`; an absent `idx`
  is 0. The type does not matter.
- With a pair, the master's placeholder and the master text style are chosen by the type of the layout's
  placeholder, not of the slide's: `title` and `ctrTitle` take the master's title; `dt`, `ftr` and
  `sldNum` the master's of that type, with words ending in the default text style; every other type the
  master's body.

### Without a pair

- Nothing of the master's placeholder is taken: no box, fill, body properties or list style.
- The words take the master's text style by the slide placeholder's own type: the title style for
  `title` and `ctrTitle`, the default text style for `dt`, `ftr` and `sldNum`, the body style for the
  others.

### Without a box

- A `dt`, `ftr` or `sldNum` slide placeholder that finds no box anywhere (none of its own, none on a
  paired layout placeholder, none on the master's) shows its words from the slide's top left corner, on
  one line and without insets, in the presentation's default text style, at the size the words state where
  they state one. The base deck's default text style gives 24 pt Times New Roman; the one of `last` and
  `last-no-dates` gives 10 pt underlined magenta Georgia.
- A slide placeholder of another type without a box is not drawn, also a `body` one that pairs with a
  `dt` layout placeholder without a box. The outline lists the words of every such placeholder that is a
  title, a body or a subtitle (`outlined`, read out of the outline pane).

### `idx="4294967295"`

- There is no pair, and the master's first placeholder of the slide placeholder's own type (`title` for
  `ctrTitle`, `body` for the types other than `dt`, `ftr` and `sldNum`) is taken whole: box, fill, body
  properties and list style.
- Where the master has no `dt`, `ftr` or `sldNum` placeholder (`last-no-dates`), a slide placeholder of
  that type takes nothing from the master, not from its body either, and its words end in the default text
  style. With a box of its own it is drawn like one of `idx` 7: in that box, without a fill. Without one it
  stands in the top left corner, as does one that pairs with a layout placeholder without a box.

### Without a text body

- A placeholder of the layout or the master without a `p:txBody` counts as one with an empty body: the
  words of the slide's placeholder end in the text style of its type, whichever of the two lacks it.
  PowerPoint writes an empty body into both when it saves.
- The first slide is drawn otherwise right after the deck opens: where the layout's or the master's
  placeholder has no body, its words are 18 pt Arial, black, without margins. That is how the page
  exported then shows them; asked for their size later, PowerPoint gives the text style's.

### Saved file

- PowerPoint keeps `type` and `idx` as they are, and leaves out the values that are the defaults:
  `type="obj"` and `idx="0"`.
