# Cuts and inherited transitions probe

Reads what a cut shows over its length, and whether a slide comes in by a transition its layout or its
master states.

```bash
python3 -I make_deck.py <work-dir>/transition-cuts.pptx cuts
python3 -I make_deck.py <work-dir>/transition-master.pptx master
../playback/run.sh <work-dir>/transition-cuts.pptx <work-dir>/transition-cuts.mp4
python3 -I read.py <work-dir>/transition-cuts.mp4 <work-dir>/transition-cuts.json
```

Each slide is one flat colour and stays 1500 ms. `read.py` prints the colours of three points of the
frame, the upper left, the middle and the lower right, for each run of like frames.

## Results

PowerPoint 16.114 for Mac, macOS 26.6.

- A cut (`plain`) takes no time, whatever length it states: the next frame shows the slide.
- A cut through black keeps its length (`fast`, `med`, `slow`, `dur-2000`, `dur-100`, `unstated`). The slide
  before stays for the first half of it, and black for the second: 263 ms of black at 500, 363 at 750, 495 at
  1000, 990 at 2000 and 67 at 100, in frames of 33 ms.
- A slide without a `p:transition` comes in by its layout's (`layout-bare`, `layout-timed`), with its kind,
  its length and its time to move on: `layout-timed` stays the 800 ms its layout states.
- A slide that has a `p:transition` keeps to it, also where it names no transition (`layout-stays`,
  `layout-black`, `layout-overridden`, and over a master that states one `master-stays` and `master-layout`).
- Where neither the slide nor its layout has one, the master's brings the slide in (`master-bare`); a layout's
  goes before it (`layout-sound` stays the 1500 ms its layout states).
- The movie holds no sound of a transition, the slide's own or another's.
