# Diagram cache probe

Has PowerPoint for macOS lay out and save the SmartArt the feature deck's `drawing/diagram-cache`
slide draws, so the slide's `dsp:drawing` is PowerPoint's own layout of the diagram rather than one
written by hand: PowerPoint lays a diagram out again from its data model and definitions when the
cache is not its own, and the comparison then measures two diagrams apart instead of the renderer.

```bash
TYPESLIDES_CLI=<path to typeslides> TYPECORE_FONTS=<app font set> ./run.sh saved.pptx
```

`deck.tsx` is a one-slide deck on the feature deck's master: a process SmartArt (`SmartArt`
component) of 「Plan」, 「Build」 with the sub-items 「Draft」 and 「Review」, and 「Ship」, in an
8128000 x 2743200 EMU frame at (571500, 3181350). `run.sh` exports it with copies of the feature
deck's `theme.ts`, `check.tsx` and `masters/`, copies it into a job folder inside PowerPoint's
container, and under the lock `$TYPESLIDES_POWERPOINT_LOCK` has `save_copy.applescript` open it, save a
copy as PPTX and close both by the job folder's name, never the active presentation.

`saved.pptx` is the copy PowerPoint 16.113.4 (build 16.113.26100421) saved; the save took 8.1 s
with PowerPoint behind the frontmost application. `typeslides import saved.pptx` writes the diagram as a
`Diagram` with its `DataModelRoot`, `DiagramDefinition`, `StyleDefinition`, `ColorTransform` and
`DspDrawing`, which `testing/feature-deck/deck/sections/drawing/diagram-cache.tsx` holds as
imported, its frame unchanged and the shape id left to the build.
