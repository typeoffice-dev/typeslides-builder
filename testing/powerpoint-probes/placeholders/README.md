# Placeholder body probe

Settles when PowerPoint for macOS applies a slide master's text styles (`p:txStyles`) to a
slide's placeholder.

```bash
python3 -I variants.py <deck.pptx> <out-dir>
osascript size.applescript <out-dir>/<variant>.pptx <slide>
```

`variants.py` writes four copies of a deck whose master sets the title style to 40 pt and whose
master and layout title placeholders have no text body: one with neither given an empty body
(`<p:txBody><a:bodyPr/><a:lstStyle/><a:p/></p:txBody>`), one with only the layout's, one with
only the master's, and one with both. `size.applescript` asks PowerPoint for the font size of a
slide's first shape, the title. Decks must sit inside PowerPoint's container
(`~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/`).

Result: the title is 40 pt only when both the master's and the layout's placeholders have a
body; otherwise PowerPoint falls back to 18 pt. Replacing the master's title style or title
shape with the ones PowerPoint writes for a new presentation changes nothing. So the deck
builder gives every placeholder shape without text an empty body.
