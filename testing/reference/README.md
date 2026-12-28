# testing/reference

PowerPoint's own renders of decks: slide PNGs through PowerPoint for macOS's `save as PDF`,
printed slides, notes pages and handouts through its print path, and the comparison of a deck's render with its
written copy's (`docs/design/coverage.md`, 「렌더 대조」), and the frames of a slide show through its
movie export (`docs/design/playback.md`). Ported from SlideGlance 1's `testing/reference`; slide
show recording stays behind until a check needs it.

```bash
cargo run --manifest-path testing/reference/Cargo.toml -- render <deck>... --out <root> [--repo-root <dir>]
cargo run --manifest-path testing/reference/Cargo.toml -- compare <pairs.tsv> <report.json> --out <dir> [--root <dir>]
cargo run --manifest-path testing/reference/Cargo.toml -- print <deck>... --output <slides|slides-black-and-white|stated|notes|handouts-N>[,...] --out <root> [--repo-root <dir>] [--relaunch-powerpoint]
cargo run --manifest-path testing/reference/Cargo.toml -- playback <deck> --plan <plan.json> --out <dir> [--movie <movie>] [--repo-root <dir>]
cargo run --manifest-path testing/reference/Cargo.toml -- slideshow <deck> --plan <plan.json> --out <dir> [--repo-root <dir>]
cargo test --manifest-path testing/reference/Cargo.toml
```

## render

Writes `<root>/<deck path under --repo-root, without .pptx>/slide-N.png`, one per slide the deck
shows (N is the slide's position in the deck; PowerPoint leaves hidden slides out of the PDF),
with `deck.pdf` and `reference.json` (status, pages, hidden slides, the deck's SHA-256) beside
them, and `<root>/report.json` for the run. Each deck is exported twice and adopted only when the
two rasters are byte-identical page for page.

PowerPoint's PDF names no slide on any page (no page labels, outline or metadata), so page `i` is
the `i`-th slide the deck shows. The rasters are checked against the page count `pdfinfo` reports,
each page once, and a PDF whose count differs from the shown slides fails with the slides it
expected and the ones it left out as hidden.

## playback

Saves the deck as a movie through `testing/powerpoint-probes/playback/run.sh` (which holds the lock
for the one deck, in a job folder under PowerPoint's container), or reads the movie `--movie` names,
and writes into `<dir>` the movie as `movie.mp4`, the frames it keeps as PNG and `movie.json`. The
plan (`testing/vrt/playback/make_deck.py` writes one beside its deck) names each slide's flat
background, the length of each click step and of the transition into the slide, the gap around
each click step (`gap_ms`), and may state the still threshold below (`"still"`) for a deck whose
still frames flicker past it. A slide without a transition may state when its steps start
(`starts`, in ms into the slide), for steps whose pictures do not tell: an exit that has left the
slide before its time, an effect that rests on its way.

Every case's deck is `deck.pptx`, and the export addresses the presentation by its file name, so the
job's copy is named after the case folder, the deck and the process (`playback-graphics-deck-4242.pptx`):
an export of another case or run that is still open in PowerPoint is never taken for this one. The
movie is read where it was made and checked against the plan before anything is written to `<dir>`:
the slides its still states show by their backgrounds, in order, are the plan's slides one to the
last, and it plays the plan's length (each slide's transition, steps and gaps) within 1 s and a tenth.
PowerPoint 16.114's movies of the playback cases ran 0.2 to 2.0 s longer than planned, while two
cases with as many slides differ by 30 s or more; every case starts from the same backgrounds, so the
length is what tells two 25-slide cases apart.

The movie is decoded by ffmpeg as BT.709 limited range (`scale=in_color_matrix=bt709:in_range=tv`)
and each frame reduced to 8 by 8 pixel means, which keeps two frames of one state within 2 levels.
A still state is a run of at least 4 frames each within 2 of the one before, runs a few frames apart
merged when the frames between stay within 6. The plan's changes, in order, are the changes
between still states, and each still state's slide is checked by its background at (8, 8). A
change's first frame is the first past 4 levels from the state before it and its last the last
past 4 from the state after; its start is half a frame before its first frame, less half of what
it shows short of its planned length, since an eased change stays under that threshold for as long
at each end. The steps of slides that state `starts` start there, all as much later as the movie
plays them (the middle one of how much later each would start by what it shows), and a still state
within such a step is part of its change.

The frames kept are each still state's middle frame and, in each change, the frames nearest a
quarter, a half and three quarters of its planned length. `movie.json` records the header keys of
`report.json`, the export, the ffmpeg version, the decoding, the deck's and the movie's SHA-256, the
movie's size and time base, the reading's thresholds, each change's first, last and start time and
each kept frame's file, presentation time, slide, step (none for a transition) and time into it.
Two exports of the playback deck in one session decode to identical frames (`ffmpeg -f framemd5`).

## slideshow

Plays slides of the deck as slide shows on the main display through
`testing/powerpoint-probes/slideshow/run.sh`, which holds the lock for the whole burst and brings
PowerPoint to the front for it, and writes into `<dir>` the pictures each slide's script takes and
`show.json`. A movie export plays a deck's timings and never a trigger sequence, so a trigger is
read this way. Each slide whose plan holds a `script` (`testing/vrt/playback/make_deck.py --show`,
`--triggers`) is shown alone, and its script's steps run in order: the right arrow, a press on a
shape, a wait, a picture (`drive.py` documents the steps).

Keys and presses go through `click.swift`, which prints when it posted each, and pictures through
`grab.swift` (ScreenCaptureKit), which prints when the picture was asked for and when it came back,
all on CLOCK_UPTIME_RAW. `show.json` records each show's inputs with their times from the show's
start and each picture's slide, the time it was asked for (`captured_at`) and how much later the
moment it shows can be (`window_ms`, about half a second on this Mac); no position is written, since
the playback VRT replays the inputs through the show plan.

The pointer rests on the clicked shape from before each show starts, and a script clicks one shape.
PowerPoint 16.114's show does not take a pointer move a program posts (a CGEvent) during the show
as the pointer coming over a shape: after such a move a press in the middle of the trigger's box was
taken as the show's own click and advanced it, and such moves started no `onMouseOver` or
`onMouseOut` sequence either; with the pointer resting there from the start, the same press played
the trigger (1024, 1002 pt on the 2048 x 1280 pt display, the shape spanning 896 to 1152 pt across
and 917 to 1088 pt down). This is a limit of how the references are made, not a rule of a person's
clicks.

Each picture is taken from the display's colour space to sRGB through the profile the capture
carries and cut to the slide; a picture whose corner is not the slide's background stops the run.
PowerPoint draws its show control bar over the slide's lower left corner for the whole show; the
deck keeps that corner empty, and the tool records as each picture's `chrome` the box of whatever
is drawn there (every pixel of the lowest 6 % and leftmost 20 % of the slide that is not its
background, grown by 4 px for the bar's soft edge). On this Mac the box is 484 x 64 of a
4096 x 2304 picture. `show.json` also records the header keys of `report.json`, the deck's path and
SHA-256 and the plan.

## compare

Each line of `pairs.tsv` is an original deck and its written copy, tab separated. The original
is exported twice and the copy once, by the same PowerPoint, and each slide gets two figures:

- the tolerance: the original's first render against its second;
- the difference: the original's first render against the copy's.

A figure is the number of pixels where any channel differs and the largest channel difference.
A slide exceeds its tolerance when its difference has more pixels or a larger channel difference
than its tolerance, or the renders differ in size. A pair with a slide exceeding its tolerance is
compared again, with fresh renders in new sessions, until a comparison finds every slide within
its tolerance or three comparisons have been made, and is `DIFFERENT` only when every comparison
exceeds it. The comparisons before the deciding one are kept in the report as
`earlier_attempts`, with `comparisons` (how many were made) and `sessions_disagreed` (how many
found a slide past its tolerance). The renders of a `DIFFERENT` pair are kept under
`<dir>/<n>-<copy name>[-again<k>]/` for a person to look at; every other render is removed.

A pair whose original the corpus data marks as one PowerPoint asks to repair as it is
(`testing/corpus/sources.json`, `powerpoint_repairs`) is classified as `testing/powerpoint-open`
classifies it, from the same data through its `report.py expected`: when PowerPoint stops at a
dialog on it, the pair is `EXPECTED_REPAIR`, which is listed and counted but is neither `ok` nor a
failure. Every pair so marked records the reason as `expected_repair`; one that PowerPoint opened
without asking keeps its result and is printed as a warning, since the mark no longer holds for that
PowerPoint. A pair that stopped at a dialog records `stopped_at: "dialog"`.

Two things in a deck keep `PowerPoint` from drawing it the same way twice, and the compare draws
such a pair from copies of both decks that remove them (the other parts are copied byte for byte):

- A deck whose slides are all hidden: `PowerPoint` saves an empty PDF for it, so the copies show
  every slide. The hidden flags of the original and the copy must match first.
- A deck with date and time fields (`<a:fld type="datetime...">`): `PowerPoint` draws the current
  time in such a field (16.114 shows `10/19/26 7:12:34 PM` for a field that stores
  `2011-12-19 10:20:04 AM`), so two exports differ by the seconds between them. The copies turn
  each field into a plain run holding its properties and stored text. The fields of the original
  and the copy (type and stored text, in deck order) must match first.

The pairs for the round trip are the corpus decks and the packages `testing/roundtrip --out`
wrote for them:

```bash
while read -r d; do printf '%s\t%s\n' "$d" "target/roundtrip-out/$(echo "$d" | sed 's|/|__|g')"; done \
  < target/decks.txt > target/pairs.tsv
cargo run --manifest-path testing/reference/Cargo.toml -- compare target/pairs.tsv \
  testing/reference/report.json --out target/compare --root $PWD/target
```

`report.json` in this folder is the committed result of that run. Its format is
`testing/powerpoint-open`'s (the header keys come from its `report.py header`); each deck adds
`written`, `written_sha256` and `slides`, one entry per slide with `pixels`, `max_delta`,
`size_mismatch`, `tolerance` and `verdict`. The results counted are `ok`, `DIFFERENT`, `ERROR` and
`EXPECTED_REPAIR`; the command exits 1 when a pair is `DIFFERENT` or `ERROR`.

## Tolerance

The tolerance is measured per slide, by rendering the original twice. On PowerPoint 16.113.4
(build 16.113.26100421), macOS 26.1, two full runs over the 101 corpus decks (172 slides each)
measured these figures:

- Within one session, PowerPoint drew 171 slides byte for byte the same on both exports in the
  committed run. Slide 2 of `generated/greek-bullets.pptx` differed in 121 pixels (largest channel
  difference 100), which became that slide's tolerance; its copy matched the first render exactly.
- Across sessions, on the other run, the copy of `generated/greek-paragraphs.pptx` differed from
  the original on slide 2 by the same 121 pixels while the original's two renders were the same.
  Compared twice more, the pair came back the same, and a fresh render of the original matched
  that comparison's renders of the original exactly, so the copy's render was the outlier.

In `greek-paragraphs.pptx` the pixels are four Greek glyphs of the attribution line, anti-aliased
differently and visually identical; the `greek-bullets.pptx` renders were not kept, so only its
figure, the same one, is known. Because the noise also falls between sessions, where the within-session
tolerance cannot see it, a pair is compared again before it is reported `DIFFERENT`. In
`generated/latin-table.pptx` one text line of slide 1 is anti-aliased differently in some sessions:
1 of 9 first comparisons on a quiet machine, and two comparisons in a row once on a loaded one
(corpus batch of 2026-11-26), so a difference counts only when three comparisons find it.

A copy is compared with whichever of the original's two renders it is nearer to. PowerPoint 16.114
draws parts of some slides differently from one export to the next: on slide 1 of
`testing/consistency/decks/shadow-transform.pptx` the far end of a skewed, blurred shadow
(a 15 by 39 pixel box) took three forms over two sessions on 2026-10-21. The original's two renders
differed there in 434 pixels (largest channel difference 9), the copy's render was 476 pixels from
the first and 324 from the second, and in the second session the original's renders agreed while
the copy's render was the first session's first render of the original, pixel for pixel. So a slide
a later comparison still finds past its tolerance is judged over the renders of every comparison
so far: the copy's renders against the original's, the nearest pair counted, within the largest
difference between any two renders of the original.

Detection: a copy of `generated/latin-bullets.pptx`'s written package with its title changed from
"Latin script" to "Latin scripts" is `DIFFERENT` on slide 1 on every comparison (174 pixels on the
first, largest channel difference 255), while the unchanged copy is `ok`.

## print

```bash
cargo run --manifest-path testing/reference/Cargo.toml -- print <deck>... \
  --output notes,handouts-2,handouts-3,handouts-4,handouts-6,handouts-9 --out <root> \
  [--repo-root <dir>] [--relaunch-powerpoint]
```

Writes `<root>/<deck path under --repo-root, without .pptx>/<output>/page-N.png`, one per printed
page at 96 dpi on the paper PowerPoint printed on, with `print.pdf`, `fonts.txt` (`pdffonts` of
it) and `reference.json` (status, output, pages, the paper in points, the `print options` the
print was made with, the deck's SHA-256) beside them, and `<root>/report.json` for the run. The
outputs are `slides`, `slides-black-and-white`, `notes` and `handouts-N` with N one of 2, 3, 4, 6
and 9: the output types and colours PowerPoint's `print options` offer to AppleScript, which have no
one-slide handout and no grayscale. `stated` prints with the settings PowerPoint reads from the deck's
`p:prnPr`, grayscale among them. Each output is printed twice and adopted only when the two rasters are byte-identical page for page.

PowerPoint's `save as PDF` writes the slides in colour, each a page of its own size, whatever
`print options` say, so slides on paper or without colour, notes pages and handouts come only from
`print out`. `print out` goes to the printer PowerPoint holds as its
`active printer`, which is read-only; it ignores `print to file`. PowerPoint 16.114 takes that
printer from the system's default when it starts and keeps it: every deck it opens afterwards
reads the same `active printer`, whatever the default is when the deck is opened or printed. So a
print reaches another queue only from a PowerPoint started while that queue is the default.

The job is taken off a printer queue whose device is a port on the loopback address:

```bash
lpadmin -p TypeSlides_Reference -E -v socket://127.0.0.1:49631 \
  -P testing/reference/typeslides-reference.ppd -D "TypeSlides reference (to the reference tool)"
```

The queue's PPD passes PDF through unfiltered, so what arrives on the port is the PDF macOS made of
PowerPoint's print. Only `reference` listens on the port, and only during a print; a job sent to
the queue at any other time goes nowhere. The tool never adds, changes or removes a queue.

A run prints every deck and output in one batch, under the PowerPoint lock:

1. When PowerPoint is running, the run stops unless `--relaunch-powerpoint` is given; with it,
   the run stops when any presentation is open at all, since the run's job folder does not exist
   yet. Quitting PowerPoint needs the person's consent. The run also stops before anything
   happens when `TYPESLIDES_SCREEN_WINDOWS` names no built `testing/powerpoint-probes/screen-windows.swift`
   (`swiftc -O -o <path> testing/powerpoint-probes/screen-windows.swift`) or there is no default
   printer; the default's `printer-info` is the printer PowerPoint must read in step 5.
2. `print-switch.sh` records the default printer (`~/.cups/lpoptions`, byte for byte), the
   `org.cups.PrintingPrefs` domain and the jobs already queued; pauses every other installed queue
   (`cupsdisable`; a printer macOS only discovered on the network has no queue and is left
   alone); makes `TypeSlides_Reference` the default (`lpoptions -d`, which macOS also copies into
   `PrintingPrefs` `LastUsedPrinters`) and turns off `UseLastPrinter`.
3. Inside the switch, PowerPoint is quit if it runs and started shown but not activated
   (`open -g`): a PowerPoint started hidden (`open -g -j`) holds no printer, its `active printer`
   reading missing value. Its windows are drawn behind the application in front; when PowerPoint
   comes in front during the batch, the application that was in front is put back and the run's
   stderr says so. A deck of the batch is opened first to read `active printer`, and the batch
   stops unless it is the reference queue. Each print is made with the port already taken and its
   script killed by its pid after a timeout, and PowerPoint is quit again whatever happened, so it
   never keeps the reference queue past the switch. Before each quit every open presentation is
   listed by its full name, and the quit happens only when each one is a copy in this run's job
   folder. After each launch, with no presentation open, a PowerPoint window on screen
   (`screen-windows`) that accessibility does not list, or a dialog, is a prompt: it gets Escape
   posted to PowerPoint's process, and one that stays stops the run.
4. A trap, on any exit of the switch, cancels by its id any job of its own on a paused queue
   (before the queue is enabled again, which would print it), restores the recorded default and
   preferences (`defaults import` keeps a key the export lacks, so `UseLastPrinter` is restored on
   its own), enables the queues and checks the default is back; a problem found there stops the
   run.
5. PowerPoint is started again with `open -g`, its screen is checked as in step 3, and a deck of
   the batch is opened to check that its `active printer` is the restored default's
   `printer-info`. Then it is quit (as in step 3) and started hidden (`open -g -j`), as every other
   run starts it. The job folder is removed only when PowerPoint lists none of its decks.

The run's stderr names what it saw: the presentations open at each quit, the screen after each
launch, the restore and the printer read after it.

The print script refuses to print (error 1004) unless the presentation's `active printer` is the
reference queue, so no page reaches a real printer even when the switch did not take. PowerPoint
16.114 answers missing value for `active printer of print options`; the value is read from the
`properties` record.

```bash
cargo run --manifest-path testing/reference/Cargo.toml -- printer-probe <deck> --relaunch-powerpoint
```

reads, with no printer changed and nothing printed, which printer a PowerPoint started with
`open -g` takes: under the lock, it quits PowerPoint (only when no presentation is open at all),
starts it with `open -g`, opens a copy of the deck and keeps it open while it reads its `active
printer` at 0, 5, 15, 30 and 60 s, each reading with how PowerPoint shows itself on stderr (its
process's `visible`, each window's subrole and title, its windows on screen, the application in
front), closes it, quits PowerPoint and starts it hidden. It prints the first printer read that
is not missing value (else the last) beside the default's `printer-info`.

A `kill -9` of `print-switch.sh` skips its trap and leaves the default switched and the queues
paused. Put them back by hand: `lpoptions -d <the default lpstat -d named before>`,
`cupsenable <queue>` for each paused queue, `defaults delete org.cups.PrintingPrefs
UseLastPrinter`, and check `lpstat -d -p` and `lpstat -o`.

## How it drives PowerPoint

- PowerPoint is sandboxed, so each deck is copied into a job folder under
  `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/` and the PDF is saved
  there; the folder is removed afterwards.
- A deck's exports run as one session under the machine-wide lock `$TYPESLIDES_POWERPOINT_LOCK`
  (`/tmp/typeoffice-powerpoint.lock` by default): the binary runs itself as `reference export`
  under `lockf`.
- The script saves the presentation whose full name holds the job folder, never the active
  presentation, re-checks it before closing it, and closes only that one, without saving. On a
  timeout or a failure the deck is closed by name. A dialog is cancelled through
  `testing/powerpoint-probes/cancel-dialog.applescript`, the repair prompt drawn inside a document
  window included; one that stays open stops the run, since every later open would fail. A dialog
  already up before an open is not this deck's: it is left alone and the run stops.
- A PowerPoint started hidden (`open -g -j`) lists each document window to accessibility as an
  `AXDialog` titled with the deck's name, with its three window buttons and no text, from the open
  to the close. A text-less dialog with buttons titled with a deck the run opened (the file name
  or the name without `.pptx`) is that deck's window and never a prompt; its titles are passed to
  `cancel-dialog.applescript`, which never presses, raises or sends Return to such a window. The
  repair prompt drawn inside a document window exposes no button, so it stays a prompt whatever
  the window's title.
- Unlike SlideGlance 1's tool, `render` and `compare` never quit PowerPoint and never refuse to
  start beside another open presentation: another run, or a person, may be using the same
  PowerPoint, and their presentations are never read, saved or closed. `print` quits PowerPoint
  only as 「print」 says, never with a presentation open that is not a job copy.

## Rasteriser

`pdftocairo -r 96 -png` (poppler), recorded in each report with its version. `pdftocairo`, not
`pdftoppm`: poppler's Splash rasteriser puts each glyph at a whole-pixel vertical origin, which at
96 dpi lifts text by 0.13 to 0.53 px (measured in SlideGlance 1). SlideGlance 1 drew each page at
eight times 96 dpi and reduced it through the filter its renderer used; that filter is not in this
repository, so pages are drawn at 96 dpi directly.
