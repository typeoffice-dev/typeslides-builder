# Transition probe

Settles what PowerPoint for macOS writes for an extension transition (the `p14` transitions of
PowerPoint 2010, `p15:prstTrans` of PowerPoint 2013 and the morph transition `p159:morph`) when
it saves a deck, and whether it writes a fallback transition for consumers that do not know the
extension.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir>
```

`make_decks.py` writes one deck per case from `testing/corpus/decks/generated/latin-bullets.pptx`,
its first slide's transition the case's extension transition with `spd="slow"` and
`p14:dur="1250"`, inside `mc:AlternateContent` with no `mc:Fallback`; one case adds a fallback of
its own (`p:fade`). `run.sh` has PowerPoint open each deck and save a copy
(`../smartart-drawing/save_copy.applescript`) under the PowerPoint lock (`../lib/powerpoint.sh`,
which closes each deck on every way out),
and `read.py` writes what each saved copy holds into `readings.json`.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1; one run, 597 s in PowerPoint. Every copy
reads `Microsoft Macintosh PowerPoint` in `docProps/app.xml`.

| Case | What PowerPoint saved |
| --- | --- |
| every `p14` transition, `p15:prstTrans` and `p159:morph` | The transition bare in `p:transition`, with no `mc:AlternateContent` and no fallback: `<p:transition spd="slow" p14:dur="1250"><p14:vortex dir="u"/></p:transition>`, the extension's namespace declared on the element. An attribute at its schema default is left out (`vortex dir="l"`, `doors dir="horz"`, `wheelReverse spokes="4"`). |
| a standard transition with `p14:dur` (`fade-dur`, `push-dur`) | The same: bare, with `p14:dur` on `p:transition`. |
| `flash-authored-fallback` | The alternate content kept as written: `mc:Choice Requires="p14"` with the flash, `mc:Fallback` with the fade. |

Every case above gave PowerPoint the transition inside an `mc:AlternateContent` with no
`mc:Fallback`. A transition given bare saves differently. These
decks were saved once each by the same PowerPoint, with `../smartart-drawing/save_copy.applescript`:

| Deck given to PowerPoint | What PowerPoint saved |
| --- | --- |
| `testing/decks/quarterly` written by `typeslides export` with a morph pair across its `plan` and `motion` slides, `motion`'s transition `<p:transition spd="slow"><p159:morph option="byObject"/></p:transition>` | `mc:AlternateContent` with `mc:Choice Requires="p159"` holding the morph transition and `mc:Fallback` holding `<p:transition spd="slow"><p:fade/></p:transition>`; both `!!revenue` names kept |
| the same with `option="byWord"`; with `p14:dur="1250"`; with `<p14:vortex dir="u"/>` instead | The same form: the choice requires `p159` (`p14` for the vortex), keeps `p14:dur` where given, and the fallback is `p:fade` |
| `latin-bullets.pptx` with the bare morph transition on its slide | The same form, fallback `p:fade` |
| the first deck with the morph transition moved into an `mc:AlternateContent` with no `mc:Fallback` | The transition bare, as in the table above |

So PowerPoint for macOS keeps a transition in the form it read when that form has no fallback, and
otherwise saves an extension transition in alternate content with a `p:fade` fallback of its own.
Which fallback it writes for every transition is the subject of the next section.

## Fallbacks

Settles the fallback PowerPoint writes for every `p14` transition kind, `p15:prstTrans` preset and
`p159:morph` option with every value of each attribute, and how the attributes and child of
`p:transition` carry into it. The writer writes that form (`crates/typeslides-registry/src/transition.rs`).

```bash
./run_fallbacks.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir>
./run_proof.sh <target>/tmp/transitions.pptx ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<work-dir>
```

`fallback_cases.py` lists the cases and the deck each goes in; `make_fallback_decks.py` writes one
slide per case over `latin-bullets.pptx`'s masters, each slide's transition bare in `p:transition`
with the extension's namespace declared on the element, since a deck written that way saves with
PowerPoint's own fallback. `run_fallbacks.sh` has PowerPoint save a copy of each deck named in `DECKS`
through `save_checked.sh`, one PowerPoint lock hold per deck, and stops at the first deck that does
not save cleanly: a dialog or untitled window before the open, a repair prompt (cancelled with
`../cancel-dialog.applescript`), or a missing or empty copy. `read_fallbacks.py` writes what each
saved slide holds into `fallbacks.json`, namespace declarations left out. `run_proof.sh` has
PowerPoint save the deck the writer wrote for every case
(`crates/typeslides-doc/tests/tsx_deck/transitions.rs` leaves it as `transitions.pptx`) and
`read_proof.py` compares each slide's, layout's and master's transition with the saved one into
`proof.json`.

### Results

PowerPoint 16.113.4, macOS 26.1; decks saved 2026-10-17, 334 cases.

| Given (bare) | What PowerPoint saved |
| --- | --- |
| every `p14` transition (`flash`, `honeycomb`, `vortex`, `switch`, `flip`, `ferris`, `gallery`, `conveyor`, `ripple`, `glitter`, `prism`, `doors`, `window`, `shred`, `flythrough`, `warp`, `pan`, `reveal`, `wheelReverse`) with every value of each attribute | `mc:Choice Requires="p14"` holding the transition, an attribute at its schema default left out; `mc:Fallback` holding `p:transition` with `p:fade` in place of the extension |
| `p15:prstTrans` with each of `fallOver`, `drape`, `curtains`, `wind`, `prestige`, `fracture`, `crush`, `peelOff`, `pageCurlDouble`, `pageCurlSingle`, `airplane`, `origami`, with and without `invX` and `invY` | The same with `Requires="p15"`, the preset kept as given (`fallOver` too) |
| `p15:prstTrans prst="unknownPreset"` | The transition replaced by `p:fade`; with `p14:dur`, saved as a standard transition with a duration (below) |
| `p15:prstTrans` with no `prst` | PowerPoint asks to repair the deck |
| `p14:switch`, `p14:flip`, `p14:ferris`, `p14:gallery`, `p14:conveyor` with no `dir`, a deck of one slide each (PowerPoint 16.114) | PowerPoint asks to repair the deck |
| the other `p14` transitions with no attribute, a slide each in one deck (PowerPoint 16.114) | Opened without a prompt; each plays by its schema defaults, the `warp` outwards |
| `p159:morph` with each of `byObject`, `byWord`, `byChar` | The same with `Requires="p159"` |
| a standard transition (`p:fade`, `p:push`, `p:wipe`, `p:cut`, `p:wheel`, `p:split`, none) with `p14:dur` | `mc:Choice Requires="p14"` holding the transition, `mc:Fallback` holding the same transition without `p14:dur` |
| a standard transition without `p14:dur` | Bare, as given |
| `p14:dur="2000"` with no child, `advClick`, `advTm` or `p:sndAc`, with or without `spd` | No transition |
| a transition with no child and any other `p14:dur` (1975, 1999, 2001, 2025, 3000, 10000 among the measured), or `p14:dur="2000"` with `advClick`, `advTm`, `p:sndAc` or a `p:fade` child | Kept, by the rules for a standard transition |

2000 ms is the duration PowerPoint gives its "None" transition, so a transition that states nothing
else is saved as none; the writer refuses it, and the reader keeps alternate content holding one
(`tdf160487.pptx` and `tdf165261.pptx` of the LibreOffice corpus) as read.

In every fallback, `spd`, `advClick`, `advTm` and `p:sndAc` are those of the saved choice, and
`p14:dur` is left out. The fallback depends on nothing else: neither the extension's attributes nor
its kind change it.

PowerPoint sets `spd` from `p14:dur`, overwriting a given `spd` (the duration sweep, 0 to 3000 ms in
25 ms steps on `p14:vortex` and `p:push`):

| `p14:dur` | `spd` saved | `p14:dur` saved |
| --- | --- | --- |
| 0 to 500 | `fast`, left out as the default | kept, except 500 |
| 525 to 750 | `med` | kept, except 750 |
| 775 and longer | `slow` | kept, except 1000 |

A duration equal to its speed's own (500, 750, 1000) is left out; a standard transition left with
no `p14:dur` is then saved bare. `spd="fast"` is left out in every case that gave it (each with an
extension or `p14:dur`).

### Proof

PowerPoint 16.113.4 saved the deck the writer wrote for every case (332 slides, each case authoring
the transition it gave PowerPoint, or PowerPoint's saved transition where PowerPoint changed its
child element), with an extension transition on the master and on a layout. All 334 transitions
came back as written, namespace declarations left out (`proof.json`). PowerPoint declares the
required namespace on `mc:AlternateContent` and adds `xmlns=""` to an `mc:Fallback` it read, where
no default namespace is in scope; the writer declares the namespace on the part's root, and the
reader takes either.
