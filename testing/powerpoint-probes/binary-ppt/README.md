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
python3 -I clean.py --without-copies <dir>/*.ppt
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir> <dir>/*.ppt
python3 -I clean.py <work-dir>/*.pptx
```

`make_decks.py` writes the decks; `run.sh` has PowerPoint open each binary presentation and save it as a
PPTX and as a PDF. `clean.py` takes the name of the person who saved a file out of it, and with
`--without-copies` also the copies PowerPoint 2007 and later put beside the shapes they save in the older
format, which they would read in place of the shapes.

## What PowerPoint 16.114 makes of a table

A table is a group whose property 0x039F says so: a rectangle for each cell and a line for each border.

| Part of the table | Rule |
| --- | --- |
| Columns and rows | The edges of the cells give the grid. A column's width lies between its edges in EMU; a row's height is rounded to EMU by itself, and the frame is as high as its rows together |
| Merged cells | A cell over several columns or rows states how many in its first place; every other place is covered (`hMerge`, `vMerge`) and holds nothing |
| Borders | A line belongs to the cells on both its sides, for every row or column it runs along; a line across a cell is its diagonal. A side without a line has no border (`a:noFill`) |
| Look of a border or a cell | What the shape leaves out has the property's own default, a black line and a white fill, and not the default of the drawing (`OfficeArtDggContainer`), which other shapes take |
| Text | The margins, the anchoring and the direction of the cell's text box; `horzOverflow="overflow"` always |
