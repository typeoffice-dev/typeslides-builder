# Binary presentation probe

What PowerPoint makes of a binary presentation (`.ppt`): the reference `typeslides_pptx`'s reader is
compared with (`testing/package-files/binary/powerpoint`), and the decks its test files are saved
from.

```bash
typeslides export base base.pptx
python3 -I make_decks.py base.pptx <dir> \
    <TypeCORE>/testing/schemas/ecma-376-geometries/presetShapeDefinitions.xml \
    ../../decks/quarterly/media/<film>.mp4 ../../decks/quarterly/media/<song>.mp3
# PowerPoint opens each deck and saves it as a PowerPoint 97-2003 presentation (.ppt).
python3 -I older_animations.py <dir>/<entrances>.ppt <dir>
python3 -I clean.py --without-copies <dir>/*.ppt
python3 -I outline_texts.py <dir>/<bullets>.ppt <dir>/<bullets in the outline>.ppt
python3 -I number_fonts.py <dir>/<bullets>.ppt <dir>/<fonts of numbers>.ppt
python3 -I carried_fonts.py <dir>/<faces>.ppt <dir>/<faces it carries>.ppt \
    ../../fixtures/embedded-fonts/powerpoint-{crimson-styles,gowun}-used.pptx
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> <dir>/*.ppt
python3 -I clean.py <work-dir>/*.pptx
```

`make_decks.py` writes the decks, and `older_animations.py` those animated the way versions before
PowerPoint 2002 animate them, from one of entrance effects. `outline_texts.py` moves the texts of the
placeholders to the outline, where versions before PowerPoint 2007 keep them, `number_fonts.py` gives
the numbers other bullet fonts, and `carried_fonts.py` puts the faces of the fonts into the file, as
PowerPoint for Windows saves them on request. `run.sh` has PowerPoint open each binary presentation
and save it as a PPTX and as a PDF. `clean.py` takes the name of the person who saved a file out of
it, and with `--without-copies` also the copies PowerPoint 2007 and later put beside the shapes they
save in the older format, which they would read in place of the shapes.

## What PowerPoint 16.114 makes of a table

A table is a group whose property 0x039F says so: a rectangle for each cell and a line for each border.

| Part of the table | Rule |
| --- | --- |
| Columns and rows | The edges of the cells give the grid. A column's width lies between its edges in EMU; a row's height is rounded to EMU by itself, and the frame is as high as its rows together |
| Merged cells | A cell over several columns or rows states how many in its first place; every other place is covered (`hMerge`, `vMerge`) and holds nothing |
| Borders | A line belongs to the cells on both its sides, for every row or column it runs along; a line across a cell is its diagonal. A side without a line has no border (`a:noFill`) |
| Look of a border or a cell | What the shape leaves out has the property's own default, a black line and a white fill, and not the default the file states for its drawings (`OfficeArtDggContainer`) |
| Text | The margins, the anchoring and the direction of the cell's text box; `horzOverflow="overflow"` always |

## What PowerPoint 16.114 makes of a shape's look

From the deck `old-looks`, saved without the copies.

| Property | Rule |
| --- | --- |
| Gradient | The angle is 90 degrees less the file's. A shaded fill of the type 7 is `scaled="1"`. With a focus of 0 and more the fill colour stands at both ends and the back colour at the focus; the stops of property 0x0197 stand in their order at a focus of 100, closed by the back colour |
| Line | Without a join: a miter of 8, but round for an ellipse, a line and a connector. Without a cap: flat |
| Shadow | The offsets, the scales and the skews as they stand, the skew from its tangent; the origin gives `algn` |
| Picture | A contrast gain above 1 is `1 - 1/gain`, else `gain - 1`; the transparent colour is `a:clrChange` |
| Opacity | Rounded up to 1/100000: 13107 of 65536 is 20000 |
| Text flow | 1 is `eaVert`, 2 `vert270`, 3 `vert`, 5 `wordArtVert` |
| Booleans of a packed property | A second table of the shape states single ones; the others stay as the first table states them |
| Connection | A connector rule names its two shapes and the numbers of their connection sites, which are the ones `a:stCxn` and `a:endCxn` state |

## What it makes of adjustments

From the deck `old-adjust`, saved without the copies: every preset with adjustments, wide and tall, as
it stands and with one value after another at two others. An older type states where its handles stand
in a square of 21600 units ([MS-ODRAW] 2.3.6.10 to 2.3.6.17). Every value PowerPoint writes is

    100000 * share * (sum of the older values, each once, twice, less once or less twice, + base) / 21600

rounded to the nearest whole number, halves away from 0. The share is 1, or the width or the height of
the shape over its shorter side for a part that runs along that side: the slant of a parallelogram, the
point of a pentagon, the head of an arrow, the lid of a can, the curl of a brace. The base is 0, 21600
for a part measured from the far side, or 10800 for one measured from the middle. An older value the
shape leaves out counts as its type's default. The table with the defaults is
`binary/preset/adjust.rs`; its test holds a wide and a tall shape of each type.

## What it makes of the fonts of a run

From the deck `old-shadowed`. A run names one font for East Asian and complex scripts together
([MS-PPT] 2.9.14), and PowerPoint 2002 adds one for each in the tags of the shape (2.9.18).

| The run states | Rule |
| --- | --- |
| Fonts of PowerPoint 2002 | `a:ea` and `a:cs` are those; the older font is not used |
| The older font alone | `a:ea` where its character set is East Asian (128, 129, 130, 134, 136), else `a:cs` |

PowerPoint for Mac neither draws with the fonts a `.ppt` carries nor writes them into the package.

## What it makes of numbers and pictures before a paragraph

From the deck `old-bullets`, with the texts at their shapes and in the outline. The character of a
bullet stands with the paragraph; a number or a picture in the tags of the text (`StyleTextProp9Atom`,
[MS-PPT] 2.9.67), the outline (`OutlineTextProps9`) or a master's style (`TextMasterStyle9Atom`).

| Part | Rule |
| --- | --- |
| Which entry | The runs of characters name it by a number of 0 to 15. Runs side by side that name one number share an entry; the next take the next entry whose place counts to their number |
| Number | `a:buAutoNum` of the scheme, `startAt` where it is above 1 |
| Font of a number | The bullet's own where the paragraph turns it on, else `a:buFontTx`. In a placeholder it is `a:buFontTx` too where the font is the one the level names while it leaves its bullets in the text's font (`number-fonts`) |
| Picture | `a:buBlip` of the picture bullet the entry names; a picture goes before a number, a number before the character |
| A bullet turned on that states no mark | That of its level in the master's style |

## What it makes of the colour of a text's shadow

From the decks `old-shades`, `old-grounds`, `old-shadowed` and `old-looks`, saved without the copies.
The file says only that a text has a shadow. A colour counts as white when each channel is 240 or more
and as black when each is below 16.

| Behind the text | Letters | Shadow |
| --- | --- | --- |
| White | any | C0C0C0 |
| Black | white | the third colour of the scheme |
| Black | any other | FFFFFF |
| Any other | black | FFFFFF |
| Any other | any other | 000000 |

What stands behind a text is the fill colour of its shape, of a gradient too and whatever its opacity,
and the back colour of a pattern; behind a shape without a fill it is the ground of the page.

## What it takes from the copy of a text

From the decks `old-words` and `old-asides`. The copy beside a shape holds its text with every letter
blanked out.

| Part | Rule |
| --- | --- |
| Look of the letters | From the copy where the older text is unaltered: fill, line, effects, highlight, underline, strike, capitals, spacing, half points, the size kerning begins at, the theme's fonts |
| A frame that shrinks its text | `a:normAutofit` with the sizes and spacings of the copy: the older text holds what the frame left of them |
| A shape the older format cannot show | Stands there as a picture; its copy holds the whole text |
| A text with an empty paragraph after its first | The older text alone, in a placeholder and in a text box, whatever size the empty paragraph states: a part of 14.5 points is one of 14. An empty first paragraph, a paragraph of a space and one of a line break leave the copy in use |
| A text on a level of its master's style that was altered after the copy was made | The older text alone: the titles of eight slides whose masters' titles were changed from 40 to 30 points in the older styles, as a version without the copies changes them |

A text that ends in the mark of a paragraph has an empty paragraph more.

## What it makes of a timeline

| Part | Rule |
| --- | --- |
| Conditions | The instance of a condition's record says its list: 1 begin, 2 end, 3 next, 4 previous, 5 the end of the iteration |
| Groups without a kind | `clickPar` under the main or an interactive sequence; under that `afterGroup` when its first effect starts after the one before, else `withGroup` |
| Colours | The space and the direction from their properties, whatever the flags beside them say. A value `#ed7d31 [5]` is the scheme colour 5, also at a key point |
| Motion by, from and to | In percent of the slide |
| Transition | Written when its speed is not fast, also without an effect |

## What it makes of the animations of versions before 2002

A shape states one effect for itself (`AnimationInfoAtom`, [MS-PPT] 2.8.2). PowerPoint reads it where
the page has no timeline; `older_animations.py` makes the decks that state each effect in every
direction and every way to start, to build and to end.

| Part | Rule |
| --- | --- |
| Animated | A shape whose order is not negative and whose build is neither 0 nor 0xFE, in the order it states |
| Effect | The preset, its kind and what it does by effect and direction: `binary/older_timing/effects.rs`. One without a counterpart (cuts, covers, uncovers, fades) becomes preset 0, which only shows the shape |
| Time | 500 ms; crawls and swivels 5 s, spirals 1 s, flashes 75 ms, 500 ms or 1 s |
| Effect that only shows the shape | Shows it 1 ms before its time ends |
| By words or letters | 300 ms for each word and 75 ms for each letter, also on the shape's ground, which has neither; one after the other (`p:tmPct` 100000, for preset 1 `p:tmAbs`) |
| Start | By a click, or the stated time after the one before it has ended |
| Build 2 to 6 | A paragraph at a time to that level, those below it with the one above them; first the shape itself where the shape appears too, else only its paragraphs |
| After the effect | 1 the colour the atom states with the next click, 2 hidden with the next click, 3 hidden as the effect ends |
| Reversed | `rev` on the build, the paragraphs from the last to the first |
| Random effect | Preset 24, with an animation of no attribute, which is not kept |

## What it makes of placeholders

A body states its type always and a size of a half or a quarter by the size byte. The date, the footer and
the slide number of a slide layout are numbered anew from 10. A slide's placeholder its slide layout has no
place for states the index 4294967295.

## What it makes of links and objects

| In the file | In the package |
| --- | --- |
| an object linked to a file, a `FileMoniker` in the storage's `\x01Ole` stream | the relationship's target `file:///C:/numbers/my%20costs.xlsx`: forward slashes, a space as `%20` |
| the range behind the path (`sales.xlsx!Sheet1!R1C1:R3C3`) | part of the same target, as it stands |
| an object beside the presentation, a `URLMoniker` with the bare name | the name, resolved against the folder the presentation is opened from |
| `ObjectUpdateEnum` 1 (always) | `updateAutomatic="1"` |
| a click on an object that opens or edits it | `ppaction://ole?verb=0` and `verb=1` |
