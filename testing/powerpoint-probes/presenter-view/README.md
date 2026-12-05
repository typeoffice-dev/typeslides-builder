# Presenter view probe

Measures what PowerPoint for Mac draws in its presenter view and on the audience's display
(`docs/design/viewer.md` 「보기」 발표자 보기). A 1600 x 900 display is added (the viewer
end-to-end lane's `desktop/virtual-display.m`), a three-slide deck is shown with
`show with presenter`, the steps given are posted to PowerPoint and both displays are
captured after each `shot` step.

```bash
./run.sh <job-dir> <out-dir> '[["click",109,789],["shot","black"]]' <virtual-display binary>
```

Steps: `["click", x, y]`, `["rclick", x, y]`, `["move", x, y]`, `["key", code, mods...]`,
`["wait", seconds]`, `["shot", tag]`, in points of the main display (the presenter view is on it,
the show on the added display). The presenter view's layout moves a little between runs: read the
button places from a `start` capture first.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6.2, a 1792 x 1120 point display with the
presenter view and an added 1600 x 900 display with the show.

- The presenter view's bottom tools are the pen, zoom, black or unblack slide show, subtitles,
  camera and a more-options button. It has no all-slides button, and G does nothing in it.
- Black or unblack slide show: the audience's display turns entirely black (#000000); in the
  presenter view only the slide shown turns black, the tools, the timer, the next slide, the notes
  and the strip stay.
- Laser pointer (⌘L): a red dot with a glow stands where the pointer is over the presenter view's
  slide shown and at the same place of the slide on the audience's display; the pen button
  shows the laser's icon while it is on.
- The more-options menu holds 「다음」 · 「이전」 · 「마지막으로 본 상태」 │ 「제목」 ▸ · 「재구성한 쇼」 ▸ │
  「화면」 ▸ · 「디스플레이 전환」 · 「슬라이드 쇼 사용」 · 「포인터 옵션」 ▸ │ 「슬라이드 및 업데이트
  유지」 · 「슬라이드 업데이트」 │ 「일시 중지」 · 「쇼 마침」.

Every rule here is measured on the running PowerPoint.
