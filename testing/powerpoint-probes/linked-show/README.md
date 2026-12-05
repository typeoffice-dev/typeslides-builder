# Linked show probe

Settles what PowerPoint's slide show does when a link to another presentation is pressed: where the
linked show starts, what ending it returns to, nesting, a presentation already playing, a missing
target, a target that needs a password, a show file, a relative path and the forms a link can name
a slide in.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir> <shots-dir> [<scenario>...]
./presenter.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir> <shots-dir> <virtual-display binary>
```

`make_decks.py` writes `links.pptx` (four slides, its second holding one button per case: a file
link, a hyperlink with no action, a path into a folder below, a whole `file:` path, a show file, the
deck itself, a link to slide 3 by `hlinkpres`, a file link with a `#-1,3,` fragment, a missing
file, a password-protected deck and a deck that needs repair), `other.pptx` (three slides, its second
linking `third.pptx` and back to `links.pptx`), `third.pptx` (two slides, its first linking
`other.pptx`), `sub/other2.pptx`, `other.ppsx`, `locked.pptx` (the corpus deck protected by the
password `tika`) and `broken.pptx`. `drive.py` starts the show of `links.pptx` under the
PowerPoint lock, presses the slide onto slide 2, moves the pointer onto a button and presses it
(`../shape-editing/mouse.swift`, PowerPoint in front for the presses), presses Escape posted to
PowerPoint's process, and prints after each step PowerPoint's windows (a slide show window is titled
with its presentation), its presentations and the dialogs it shows; a capture of the main display
is kept per step. A dialog is answered with 취소, never with Return. `presenter.sh` does the same
with the presenter view on the main display and the show on an added display (the viewer end-to-end
lane's `desktop/virtual-display.m`), under that lane's display lock.

Reading a slide show view through AppleScript (`slide index of slide of slide show view`) while the
show runs makes PowerPoint take the next press on a link as a press on the slide: the views are read
only with `READ_VIEWS` set, and the slide shown is read from the captures. A press on a link still
fails now and then (the show moves on as for a press on the slide), and a press given seconds after
the slide came, with a reading between, opened nothing in every run (the control `timed-control.pptx`
opened when pressed at once); a case is repeated until a press opened before a rule is read from it.

## Results

PowerPoint 16.114 for Mac, macOS 26.6, 2026-11-17.

| Case | What PowerPoint did |
| --- | --- |
| File link to `other.pptx`, a hyperlink with no action, `sub/other2.pptx`, a whole `file:` path, `other.ppsx` | opened the presentation unasked as a slide show of its own, at its first slide |
| `hlinkpres?slideindex=3`; a file link to `other.pptx#-1,3,` | opened unasked at slide 3 (`hlinkpres` in three runs) |
| Escape in the linked show | the linked show ended, its presentation was closed, and the linking show was back on the linking slide |
| The linked show played past its end screen | the same: its own end screen, then the linking show on the linking slide |
| A link in the linked show to `third.pptx` | `third.pptx` opened over it; played to its end, the linked show was back on the slide that linked it |
| The deck linking itself, in its own show | the show went to its first slide; no presentation opened (two runs) |
| `other.pptx` linking back to `links.pptx`, whose show stands under it | the linked show stayed as it stood and no presentation opened; the Escape after it ended both shows and left `other.pptx` open (two runs) |
| `gone.pptx` (missing) | the security prompt 「잠재적 보안 문제」 naming the whole path, 취소 · 열기 |
| `locked.pptx` (password) | 「열기 암호」, 열기 · 취소 |
| `broken.pptx` (a graphic frame PowerPoint asks to repair) | before anything opened, the prompt 「"<whole path>" 여는 중」 「파일이 바이러스를 포함하고 있거나 컴퓨터를 손상시킬 수도 있습니다. ...」 「이 파일을 열까요?」 취소 · 확인; 취소 left the show on the linking slide (what follows 확인 was not taken) |
| `timed-still.pptx`: the link pressed on a slide that moves on after 8 s, the linked show kept for about 14 s, then Escape (`LINKED_DECK=timed-still.pptx ./run.sh ... timed-still`) | back on the linking slide, which stood a few more seconds and then moved on: its time did not pass under the linked show and went on from where it stood |
| `timed.pptx` (the same slide playing a video), five presses | no press opened the linked presentation |
| `media.pptx`: the video slide first, its link pressed the moment the show stands, the linked show kept 11 to 14 s, then Escape (`LINKED_DECK=media.pptx ./run.sh ... media`, two runs) | the video's frame counter read 7 s about 2.5 s after the return and then ran on at its rate: it paused at the press and went on from that frame on return (it neither played on under the linked show, which would have read about 20 s, nor started again) |
| The file link pressed on the show's display while the presenter view runs (`presenter.sh`) | the linked presentation opened with a presenter view and a slide show of its own: the presenter view showed its slide, its next slide, its notes, its slide strip and a timer started again; Escape ended both and the linking presenter view and show were back |

The show-links probe (2026-10-22) recorded a prompt for its `hlinkpres` link to another
presentation; here the same action opened its presentation unasked.
