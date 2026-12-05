# Run merge probe: which adjacent runs PowerPoint joins when it saves

Whether PowerPoint writes adjacent runs back as they were or joins them, by what their run
properties state; tier B's canonical form and the import's spell-check fold
(`docs/design/import-restructuring.md`, 「같음의 등급」) follow it.

```bash
D=~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<job>
python3 -I make_deck.py ../../consistency/decks/auto-numbering.pptx "$D/probe.pptx"
lockf -k /tmp/typeoffice-powerpoint.lock osascript ../smartart-drawing/save_copy.applescript \
  "$D/probe.pptx" "$D/saved.pptx" probe.pptx saved.pptx
python3 -I extract.py "$D/saved.pptx"
```

`make_deck.py` writes one text box per case over a deck PowerPoint wrote; `extract.py` prints
each box's runs as PowerPoint saved them.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6, one open and save.

| Runs in the deck | Runs PowerPoint writes |
| --- | --- |
| two, both `lang="en-US"` | one, `lang="en-US"`, the text joined |
| two, no run properties | one, the text joined |
| two, `lang="en-US" dirty="0"` and `lang="en-US" dirty="0" err="1"` | two, as written |
| two, `lang="en-US"` and `lang="de-DE"` | two, as written |

PowerPoint joins adjacent runs whose run properties are the same; runs that differ in any
attribute, the spell-check state included, stay apart.
