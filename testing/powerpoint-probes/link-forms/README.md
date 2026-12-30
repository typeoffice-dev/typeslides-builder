# Link forms probe

Settles that PowerPoint takes every click link form the `hyperlink` and `href` conveniences write
(components.md 「하이퍼링크」) as its own, and what it does with a link to a custom show the deck does
not have.

```bash
python3 -I make_cases.py <typeslides> <out-dir>    # one deck per form, from testing/decks/quarterly
./run.sh <out-dir>                         # open, save as a presentation, read the screen
./run.sh <out-dir> --open-only             # open, wait ten seconds, close, read the screen
```

`run.sh` holds the PowerPoint lock for the whole batch, works in a job folder inside PowerPoint's
container, and after each deck reads PowerPoint's on-screen windows: a prompt still up is captured
(`<deck>-prompt.png`), cancelled with Escape posted to PowerPoint's process and recorded in
`results.txt`. A deck left open stops the batch.

## Results

PowerPoint 16.114 (macOS 26.6), 2026-11-16.

| Deck | Click written | What PowerPoint did |
| --- | --- | --- |
| `first`, `last`, `next`, `previous`, `viewed`, `end` | `r:id=""`, `action="ppaction://hlinkshowjump?jump=firstslide"` (`lastslide`, `nextslide`, `previousslide`, `lastslideviewed`, `endshow`); `first` with `tooltip` | opened under its own name, saved, the click written back unchanged |
| `show`, `showOnce` | `r:id=""`, `action="ppaction://customshow?id=0&return=true"`, and without `&return=true` | the same |
| `web`, `pic` | a relationship to the address, `tooltip` | the same (a shape and a picture) |
| `line` | a relationship to the address on a connector | the same |
| `showMissing` | `ppaction://customshow?id=7`, a custom show the deck does not have | opened under its own name, then the repair prompt (「PowerPoint에서 showMissing.pptx의 내용에 문제가 있습니다」, 취소 · 복구) within ten seconds, with or without a save; cancelled |
| `base` | none | opened and saved, nothing raised |

The builder refuses an authored link to a custom show the deck lacks (`reference-dangling`). One of
an imported file becomes a link that does nothing in the parts PowerPoint asks to repair it in
(`../numbered-jumps`), and the import tells it.
