# Random transition probe

Reads which transition PowerPoint draws for each `p:random` slide of a show, and whether a
formula's `rand` gives the same value in two shows.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir> [<deck>...]
python3 -I read.py <work-dir> readings.json
cc -O2 -o fit fit.c && ./fit <draws file> [<stride>]
```

`make_decks.py` writes three decks over `latin-bullets.pptx`'s masters, every slide a red or blue
background (alternating) under the same white marks and advancing after 600 ms: `picks.pptx`, 61
slides each entered by `p:random` (`spd="slow"`); `choices.pptx`, one slide entered by each of the 44
transitions the playback crate's random table names (`choices.json`, `<legacy kind>-<option>`); and
`rand.pptx`, one slide whose white square moves right by `rand(0.3)` of the slide's width. `run.sh`
has PowerPoint save each as a movie through `../playback/run.sh`, one deck per hold of the PowerPoint
lock, `rand.pptx` twice. `read.py` cuts each movie into its transitions (the frames between two
frames that show one slide), turns every frame so the slide it leaves is red, samples each
transition at eight even points at 64 x 36 and names each `picks` transition by the nearest
`choices` transition (`readings.json`: nearest and second, with their distances; further movies of `picks.pptx` are read
after the first). `fit.c` tries every
32-bit state of the C runtime's generator (`state * 214013 + 2531011`, draw
`((state >> 16) & 0x7fff) % 45`) against a file of the draws each transition seen may come from.

## Results

PowerPoint 16.114 for Mac, macOS 26.6, 2026-11-16.

- **Classifier**: a second movie of `choices.pptx` (`choices-again`), read against the first,
  named each of its 44 transitions as itself, the second nearest at least 1.3 times as far.
- **Picks**: six movies of `picks.pptx` (`picks`, `picks-2` to `picks-6`) gave 360 transitions, each
  named with a nearest choice at least 1.3 times nearer than the second. Per legacy kind and option:
  cut 17 and through black 7; blinds 11 and 6; checker 2 and 6; cover 9 8 6 2 6 12 8 13; dissolve 17;
  fade through black 8; pull 12 10 6 19 5 5 4 10; random bars 6 and 5; strips none; wipe 9 30 9 23;
  zoom 5 and 16; split 20 6 6 3; wheel one spoke 10 and three spokes 3.
- **Weights**: against the legacy table's weights out of 45 (cut 3, blinds, checker and random bars 2
  each, cover and pull 8 each, dissolve and fade 1 each, strips, wipe, split and wheel 4 each, zoom 2)
  the kinds give a chi-square of 109.2 on 12 degrees of freedom, past the 26.2 of the 1% level: the
  picks do not follow those weights. The playback crate picks by these counts.
- **Generator**: no state of the C runtime's generator gives the first movie's picks as twelve
  draws in a row over the table's weights (kind and option or kind alone, one to six draws a
  transition, or from state 0 after a dissolve or random bars).
- **rand**: the two movies of `rand.pptx`, made one after the other by the same PowerPoint, moved the
  square by 72 and 235 of 1920 pixels (`rand` 0.125 and 0.408): `rand` gives a show a new value.
