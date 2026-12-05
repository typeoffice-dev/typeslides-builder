# Narration probe

Settles how PowerPoint for Mac tells a recorded narration from an authored sound, which narration
flag it keeps when it saves, how it reads and writes `showNarration`, and what its movie export
plays: authored sounds across slides with trim, fades and loop, narrations, a camera narration,
recorded clicks and laser traces. The design is `docs/design/playback.md` 「소리」 and 「내레이션」.

```bash
python3 -I make_deck.py <job-dir>
./run.sh <job-dir>            # the three narration decks
./run.sh <job-dir> recorded   # the recorded deck
python3 -I read_audio.py <job-dir>/movies/<deck>.mp4 <job-dir>/<cases.json|recorded.json> [--levels]
python3 -I ../playback/read_movie.py <job-dir>/movies/<deck>.mp4 <job-dir>/<cases.json|recorded.json>
```

`<job-dir>` is a folder under `~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/`.
`make_deck.py` writes four decks over `latin-bullets.pptx`'s masters. Each slide has its own flat
background, so `read_movie.py` names a frame's slide by one pixel, and each sound is a pure tone
of its own frequency, so `read_audio.py` names the clip that sounds in each 100 ms window
(Goertzel level per tone, sounding above -40 dB of a full-scale sine). Every deck passes
`testing/ooxml-validate` before PowerPoint opens it.

`run.sh` holds `/tmp/typeoffice-powerpoint.lock` for the batch, has PowerPoint open each deck
(`deck.applescript`), read `show with narration`, save a copy into `<job-dir>/saved` (the unset
and the on decks a second time with the setting turned over) and save the deck as a movie into
`<job-dir>/movies`, and closes every deck by name. A dialog gets Escape, never Return.

The narration decks (`narration-on`, `narration-off`, `narration-unset`: `p:showPr` with
`showNarration` `1`, `0` and absent) hold the same seven slides, each `advTm` 3000 unless noted:

| Slide | Holds | Tone |
| --- | --- | --- |
| 1 `sound` | an audio object started with the slide (step 0 `playFrom(0.0)`), no narration flag | 400 Hz, 2 s |
| 2 `narration-node` | the same, flagged only by `p:audio isNarration="1"` | 600 Hz, 2 s |
| 3 `narration-shape` | the same, flagged only by the shape's `p15:isNarration` | 800 Hz, 2 s |
| 4 `narration-both` | both flags | 1000 Hz, 2 s |
| 5 `background` | a 4 s sound trimmed by 500 ms at each end, fades of 1000 ms in and out, one bookmark, `numSld` 2, `repeatCount` indefinite | 250 Hz |
| 6 `transition-sound` | entered by a fade carrying `p:sndAc`/`p:stSnd` | 1500 Hz, 0.5 s |
| 7 `after` | nothing, `advTm` 2000 | |

The recorded deck (`showNarration="1"`) holds two slides with one click step (a 0.5 s fade of a
white box) and `advTm` 4000, each with a recorded click (`p14:triggerEvt type="onNext"`) at 500 ms
and a three-point laser trace; the first writes the times without a unit (`500`), the second with
one (`0.5s`, `0.4s`). Its third slide holds a camera narration: a video object flagged by
`p15:isNarration` with a 2 s clip carrying a 1200 Hz tone.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6, ffmpeg 9.0.2.

`show with narration` and `showNarration`:

- A deck with `showNarration="1"` reads true; `"0"` and an absent attribute both read false, the
  schema default.
- Turning the setting on writes `showNarration="1"`; turning it off writes `p:showPr` without the
  attribute.

What a save keeps:

- An audio object flagged only by the shape's `p15:isNarration` is written back with
  `p:audio isNarration="1"` and without the shape extension. A node flag alone stays as it is, and
  both flags come back as the node flag alone.
- A video object flagged by `p15:isNarration` keeps the shape flag (`p:video` has no narration
  attribute).
- `numSld="1"` is dropped as the default; `numSld="2"`, `repeatCount="indefinite"`, `p14:trim`,
  `p14:fade`, `p14:bmkLst` and the transition's `p:sndAc` are kept as written.
- Recorded times written with a unit come back in milliseconds without one (`0.5s` as `500`,
  `0.4s` as `400`). Laser trace coordinates come back moved by a few EMU (1000000 as 1000125).
- `p:showPr` gains `p14:laserClr` and `p14:showMediaCtrls val="1"`.

What the movie export plays (the three narration decks give the same sound):

- Every narration plays whatever `showNarration` says, flagged on the node, on the shape or both,
  and so does the camera narration. The movie export does not follow `showNarration`.
- The sound starts when its slide starts (slide 2 shows from 3.00 s, its tone sounds from 3.1 s)
  and plays its own length.
- The background sound plays its trimmed 3 s, fades in linearly in amplitude over the first 1 s
  and out over the last 1 s, and repeats with both fades on every repeat. It plays on through slide
  6 and stops without a fade when slide 7 starts (18.58 s), the end of its `numSld` 2 slides. Its
  plateau is 80% of the file's amplitude (`vol="80000"`).
- The transition sound into slide 6 does not sound.
- No audio object is drawn in the movie while it is stopped (`showWhenStopped="0"`); the camera
  narration is drawn while it plays and disappears when it ends.
- A recorded click is replayed at its time: the box fades in from 0.53 s on slide 1 and from
  0.53 s after slide 2 starts, with the time written either way, where an unrecorded click step
  would wait half the slide's time (`../playback`).

A real recording, made by hand under the lock: a blank two-slide deck written over the same
masters, 「녹음/녹화 › 처음부터」 with the camera off and the microphone on, about 15 s per slide,
then saved. What PowerPoint wrote per slide:

- one `p:pic` named 「오디오 N」 with `a:audioFile` and `p14:media` on one media part, no
  `p15:isNarration` and no `hidden`; the file is AAC mono 48 kHz `.m4a` (`audio/mp4`);
- the icon at `a:off` (11163300, 5829300) with `a:ext` 812800 × 812800 on the 12192000 × 6858000
  EMU slide: a 64 pt square 17 pt from the right and bottom edges;
- step 0 (`delay="indefinite"` with `onBegin`) holding one `mediacall` after-previous effect with
  `playFrom(0.0)`, `dur="1"`, and a root `p:audio isNarration="1"` with `vol="80000"`,
  `showWhenStopped="0"`, `display="0"`, start `delay="indefinite"` and end `onStopAudio`;
- `advTm` 14730 and 14191 for files of 14784 and 14187 ms, in an `mc:AlternateContent` transition
  of no type with `spd="slow"` and `p14:dur="2000"`;
- no `p14:showEvtLst` or `p14:laserTraceLst` (no click or pointer during the recording);
- `p:presentationPr` without `p:showPr`; that deck reads `show with narration` true, while a deck
  whose `p:showPr` lacks the attribute reads false.

## Transition sounds in the show

The movie export plays no transition sound, so a slide show is measured instead.
`make_transition_deck.py <job-dir>/transition.pptx` writes five self-advancing slides: slide 1 with a
0.3 s 400 Hz sound started with the slide, a 1 s fade into slide 2 carrying a 0.5 s 1500 Hz sound,
a 1 s fade into slide 3 carrying a 0.4 s 1000 Hz sound with `loop="1"`, a fade into slide 4 with no
sound, and a fade into slide 5 carrying `p:endSnd`. `run_show.sh <deck> <out.wav> <capture tool>`
holds the lock, opens the deck, records PowerPoint's own sound with `capture_audio.swift`
(ScreenCaptureKit, the application's audio only, a 16 x 9 picture of which only each frame's
centre colour is printed), runs the show from slide 1, ends it after 18 s and closes the deck.
`read_audio.py` reads the WAV.

PowerPoint 16.114, macOS 26.6, one run:

- The 1500 Hz sound starts at 7.1 s and plays its 0.5 s once; the fade into slide 2 first changes the
  picture at 7.40 s.
- The 1000 Hz sound starts at 11.4 s (the fade into slide 3 changes the picture from 11.68 s), plays
  without a gap through the fade into slide 4 (14.95 s), and stops between 17.9 and 18.0 s; the fade
  into slide 5, which carries `p:endSnd`, changes the picture from 18.28 s.
- So each sound event comes 0.28 to 0.33 s before the first changed picture of its transition, the
  same lead at all three: the sound starts and stops when the transition starts.
- The 0.3 s 400 Hz sound of slide 1's media object is in neither capture, PowerPoint's own sound or
  the whole display's (`run_show.sh ... all`, three runs in all).

Media objects in the show, three more runs with ad hoc decks of the same form:

- A 2 s media sound started with slide 2 and a 4 s one started with slide 3 (`numSld` 2) both sound
  in the whole display's capture and in PowerPoint's own, so PowerPoint plays media in its own
  process and the app capture measures it.
- A 2 s media sound started with slide 1 sounds; the next slide's sound starts 2.4 s after it on
  3 s slides, so slide 1's sound started about 0.6 s after the slide.
- Why the 0.3 s sound never sounds is not settled: its form is the same as the 2 s one's.

The WAV is deleted after reading.

## Inserted audio

PowerPoint's dictionary has no command that inserts a sound (`make new media object` fails with
error -50), so the probe drives 「삽입 › 오디오 › 파일의 오디오…」 through accessibility under the
lock: the file panel switched to list view, the file's row selected, 「삽입」 pressed, the deck saved.
A 2 s WAV in a blank 960 x 540 pt slide came back as one `p:pic` named after the file, its icon a
812800 EMU (64 pt) square at the slide's centre (`a:off` 5689600, 3022600), played by a click step
(`nodeType="clickEffect"`, `playFrom(0.0)` with `dur` the file's 2000 ms) and a `p:audio` whose
`p:cMediaNode` holds `vol="80000"` only (one slide, shown when stopped).

## Short media sounds

`make_length_decks.py <job-dir>` writes five decks, one per length (300, 500, 700, 1000 and 1500 ms),
each with a media sound of that length started with slide 1 (400 Hz) and with slide 2 (600 Hz),
3 s slides that cut to the next and an empty third slide. Each deck ran once through
`run_show.sh` with PowerPoint's own sound captured. Slide 2's start is the frame its background
first shows; slide 1's start is 3.0 s before it (`advTm`, no transition).

| Length | Slide 1 sound | Slide 2 sound |
| --- | --- | --- |
| 300 ms | none | from 0.13 s, its full length |
| 500 ms | none | from 0.07 s, its full length |
| 700 ms | none | from 0.15 s, its full length |
| 1000 ms | 0.73 s to 1.73 s | from 0.03 s, its full length |
| 1500 ms | 0.73 s to 2.33 s | from 0.03 s, its full length |

The first slide's sound starts 0.73 s late in both decks where it plays, and plays its whole length
from there; a sound shorter than that delay never starts, since its play command (`dur` the file's
length) has ended by then. On slide 2 the delay is 0.03 to 0.15 s (window and frame timing make up
the spread), so every length plays. The captures were deleted after reading.
