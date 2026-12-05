# Build list probe: what PowerPoint builds as text

Which shapes PowerPoint lists in a slide's build list (`p:bldP`) when it animates them, by what
their text body holds; the registry's build list (`crates/typeslides-registry/src/builds.rs`)
follows it. The same run saves PowerPoint's own new presentation, the default master the
import's R14 measurement compares decks with.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/typeslides-powerpoint/<job>
```

`blank.applescript` makes a new presentation and saves it (`blank.pptx`), then adds a blank
slide and saves that (`one-slide.pptx`). `make_deck.py` writes `probe.pptx` over
`one-slide.pptx`: one rectangle per text body form, each named after its case.
`measure.applescript` adds a fade through PowerPoint's own `add effect` to every shape and saves
`saved.pptx`, and `extract.py` prints the build list by shape name. Each PowerPoint step holds
`/tmp/typeoffice-powerpoint.lock` for its one deck.

## Results

PowerPoint 16.114 (build 16.114.26101123), macOS 26.6, one run.

| Text body | Build list entry |
| --- | --- |
| a run | `p:bldP grpId="0"` |
| a run, the shape filled | `p:bldP grpId="0" animBg="1"` |
| an empty paragraph (`a:endParaRPr` only) | `p:bldP grpId="0"` |
| an empty paragraph, the shape filled | `p:bldP grpId="0" animBg="1"` |
| a run of one space | `p:bldP grpId="0"` |
| an empty run | `p:bldP grpId="0"` |
| a break only | `p:bldP grpId="0"` |
| a field only | `p:bldP grpId="0"` |
| an empty paragraph, then a run | `p:bldP grpId="0"` |
| none, the shape filled | `p:bldP grpId="0" animBg="1"`; PowerPoint gives the shape a text body of one empty paragraph (`<a:endParaRPr lang="ko-KR" altLang="en-US"/>`) |

PowerPoint builds every shape that has a text body as text, whatever the body holds. A shape
without a text body keeps none when PowerPoint only opens and saves the deck
(`../effects/expected-motion.xml`); it gains one when PowerPoint animates it.

On this build `make new presentation` makes the presentation but its AppleEvent does not
return; `blank.applescript` takes the presentation as the active one once the event times out.
The new presentation has no slides, is 16:9 (12192000 by 6858000 EMU) and takes the theme
`Office 테마`, whose major and minor Latin font is 맑은 고딕 in this Korean-language PowerPoint.
