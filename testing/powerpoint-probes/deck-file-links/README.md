# Deck file links probe

Settles how a package relates a click link to a file beside the presentation: what PowerPoint
writes when it saves such a link, whether it copies the file, and what it does with a link to a
package part that holds the file.

```bash
typeslides export <deck> <exported.pptx>                       # a deck with hyperlink="linked.pptx"
python3 -I make_cases.py <exported.pptx> <out-dir>      # part, relative, whole, linked.pptx
./run.sh <out-dir>                                      # open, save beside and below, read rels
```

`run.sh` holds the PowerPoint lock for the whole batch. For each case it works in a job folder
inside PowerPoint's container holding the case deck and `linked.pptx`, opens the deck and saves it
as a presentation beside it (`saved.pptx`) and, in a second run, in a folder below it
(`sub/saved.pptx`), with `link-forms/save.applescript`. A prompt still up is captured
(`<case>-<where>-prompt.png`) and cancelled with Escape posted to PowerPoint's process; the decks
are closed by name. One line per run goes to `results.txt`, each saved deck to
`<case>-<where>.saved.pptx`.

## Results

PowerPoint 16.114 (macOS 26.6), 2026-11-18.

| Case | Link written | What PowerPoint did |
| --- | --- | --- |
| `part` | an internal hyperlink relationship to `../media/file1.pptx`, a part holding the file | the repair prompt (「…의 내용에 문제가 있습니다. 프레젠테이션 복구가 시도될 수 있습니다」, 복구 · 취소) on open, beside and below alike; cancelled |
| `relative` | an external relationship to `linked.pptx` | opened and saved; the saved package relates `Target="linked.pptx" TargetMode="External"` as written, beside and below alike, and holds no copy of the file |
| `whole` | an external relationship to the whole `file:///` path of `linked.pptx` | opened and saved; the path written back unchanged, no copy of the file |

So a link to a file is an external relationship whose target PowerPoint keeps as written, a path
relative to where the package lies included, and no file is put into the package. The exporter
writes a link to a file of the deck the same way, with the file's path from the deck folder
(components.md 「하이퍼링크」).

## Escapes in a file's name

PowerPoint 16.114 (macOS 26.6), 2026-11-18. A shape's click link was set to each file name
through PowerPoint's scripting (the shape's mouse-click action setting, its hyperlink address)
and the deck saved; separately, a deck whose links were written by hand with each target below
was opened and saved.

| File linked | Target PowerPoint wrote |
| --- | --- |
| `보고서 1.pptx` | `보고서%201.pptx` |
| `a b.pptx` | `a%20b.pptx` |
| `폴더 A/계획 2.pptx` | `폴더%20A/계획%202.pptx` |
| `plain.pptx` | `plain.pptx` |
| `a#b.pptx` | `a#b.pptx`, read back as the address `a` and the place `b.pptx` |

| Target written by hand | Target after saving |
| --- | --- |
| `보고서 1.pptx` (a bare space) | `보고서%201.pptx` |
| `보고서%201.pptx`, `100%25.pptx`, `a%23b.pptx`, `%EB%B3%B4%EA%B3%A0%EC%84%9C%201.pptx` | as written |
| `a#b.pptx` | as written |

So the target is a URI reference: a space is escaped as `%20`, Korean and the `/` between folders
are written as they are, a bare `#` starts a place in the file, and escapes are kept. The
exporter writes a link to a deck file's path with a space, `%` and `#` escaped (`%20`, `%25`,
`%23`) and every other character as it is; the import reads such a target's escapes back into
the path.
