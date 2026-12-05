# Adjust values probe

Settles which `a:avLst` contents PowerPoint for macOS opens on a preset shape and which it asks to
repair.

```bash
./run.sh ~/Library/Containers/com.microsoft.Powerpoint/Data/tmp/<work-dir>
```

`make_decks.py` (python-pptx and lxml) writes one deck per case: one slide, one preset shape filled
`4472C4`, no shape style, whose `a:avLst` states the named adjust values, in the order listed, each
at the preset's default value. `run.sh` opens every deck through `testing/powerpoint-open` (which
takes the PowerPoint lock itself) and writes `readings.json`.

## Results

PowerPoint 16.113.4 (build 16.113.26100421), macOS 26.1; two runs, 148 s and 145 s, gave the same
result for every case.

| Case | Preset (adjust values it takes) | `a:avLst` states | Result |
| --- | --- | --- | --- |
| `star5-empty` | `star5` (`adj`, `hf`, `vf`) | nothing | opens |
| `roundRect-adj` | `roundRect` (`adj`) | `adj` | opens |
| `rightArrow-all` | `rightArrow` (`adj1`, `adj2`) | `adj1`, `adj2` | opens |
| `star5-all` | `star5` | `adj`, `hf`, `vf` | opens |
| `bentArrow-all` | `bentArrow` (`adj1` to `adj4`) | `adj1` to `adj4` | opens |
| `callout3-all` | `callout3` (`adj1` to `adj8`) | `adj1` to `adj8` | opens |
| `upArrow-adj1` | `upArrow` (`adj1`, `adj2`) | `adj1` | repair |
| `rightArrow-adj2` | `rightArrow` | `adj2` | repair |
| `leftRightArrow-adj1` | `leftRightArrow` (`adj1`, `adj2`) | `adj1` | repair |
| `wedgeRectCallout-adj1`, `-adj2` | `wedgeRectCallout` (`adj1`, `adj2`) | one of them | repair |
| `star5-adj`, `star5-adj-hf` | `star5` | `adj`; `adj`, `hf` | repair |
| `blockArc-adj3` | `blockArc` (`adj1` to `adj3`) | `adj3` | repair |
| `curvedRightArrow-adj1-adj2` | `curvedRightArrow` (`adj1` to `adj3`) | `adj1`, `adj2` | repair |
| `wedgeRoundRectCallout-adj3` | `wedgeRoundRectCallout` (`adj1` to `adj3`) | `adj3` | repair |
| `bentArrow-adj1`, `bentArrow-adj1-adj2-adj3` | `bentArrow` | `adj1`; `adj1` to `adj3` | repair |
| `borderCallout1-adj4` | `borderCallout1` (`adj1` to `adj4`) | `adj4` | repair |
| `uturnArrow-adj5`, `circularArrow-adj1` | five adjust values | one | repair |
| `callout3-adj1` | `callout3` | `adj1` | repair |
| `rightArrow-reversed` | `rightArrow` | `adj2`, `adj1` | repair |
| `rightArrow-extra` | `rightArrow` | `adj1`, `adj2`, `adj3` | repair |
| `roundRect-foreign` | `roundRect` | `adj1` | repair |

The rule: PowerPoint opens a preset whose `a:avLst` is empty, or states every adjust value the
preset takes, by the standard's names, in the order the standard lists them; anything else (some of
them, one more, a name the preset does not take, the right names in another order) makes it ask to
repair. The values themselves do not matter: `testing/powerpoint-probes/up-arrow` opened values far
out of range when both were given. No deck under `testing/` breaks the rule (1804 `a:prstGeom`
scanned).

Not measured: a preset that takes no adjust value (such as `rect`) with an `a:gd`. The rule refuses
it as one value more than the preset takes, as `rightArrow-extra` was refused.

`Definition::opens_with_adjusts` in `typeslides-model` states the rule and the test
`a_preset_opens_with_none_or_all_of_its_adjust_values_in_the_standards_order` in
`crates/typeslides-model/tests/geometry.rs` checks it against every case in `readings.json`.
