# TypeSlides Builder

Decks written in React (TSX) with a fixed set of components, built into a PowerPoint model and
exported as editable PPTX; PPTX decks imported back as TSX. The fonts, text measurement and layout
the build uses come from TypeCORE, the shared library this repository builds on, so a deck is laid
out the same way wherever it is built.

## How it works

![deck.tsx is built into a PowerPoint model and written as deck.pptx; typeslides import reads a PPTX back as TSX](docs/assets/diagrams/fig-concept.svg)

A deck is a folder whose entry is `deck.tsx`. `typeslides export` evaluates the TSX in QuickJS, checks
every component and prop against the registry, measures text in the bundled fonts and lays out
every `Box`. The result is a PowerPoint model with every position resolved to EMU, written as a
PPTX that PowerPoint opens and edits. `typeslides import` goes the other way: each part of a PPTX becomes
the TSX of the components that build it. The render crates draw the same model to PNG, SVG and
PDF, and `typeslides-viewer` draws it on screen.

## Architecture

![The typeslides crates of typeslides-builder by dependency over TypeCORE, with the order typeslides export and typeslides import run them in](docs/assets/diagrams/fig-architecture.svg)

The crates live in `crates/typeslides-*`, with `apps/cli` and `testing/eval`. An arrow points from
a crate to a crate it depends on; a dependency already reached through another arrow is not drawn.
The tag at the right of a card names the TypeCORE crate it is the presentation's side of: TypeCORE
holds what every document shares (the authoring, script and document cores, the model and package
parts, fonts, text, layout, the display list and its raster, SVG and PDF backends), and the crate
here adds what a presentation is. The circled numbers give the order `typeslides export` runs the
crates in (layout is TypeCORE's), and `typeslides import` runs `pptx`, `registry` and `author` in
reverse. `render` turns the model into a display list and `playback` reads a slide's timing into
click steps and composes transitions as display lists; `typeslides render` (`apps/cli`) writes them
through TypeCORE's backends. `lang` answers the authoring queries over a built deck (`typeslides
check`, `typeslides describe`, `typeslides layout`, `typeslides children`, `typeslides catalog`,
`typeslides edit`, and `typeslides watch` answering them one after another through the incremental
path), the same answers MCP and the language server give, with their JSON schemas under
`packages/components/catalog/responses`; `typeslides lsp` runs that language server, and
`editors/vscode` starts it in VS Code. `testing/eval` is the authoring evaluation, and
`packages/components` holds the TypeScript types and the JSX runtime a deck imports, generated from
`registry`.

The repositories:

| Repository | Holds |
| --- | --- |
| `typecore` | TypeCORE, the shared library: model and package parts, fonts, text, layout, the display list and its raster, SVG and PDF backends, the authoring, script and document cores |
| `typeslides-builder` | the presentation over TypeCORE: model, PPTX codec, components and registry, TSX authoring, rendering, `typeslides` CLI and language server, design documents |
| `typeslides-viewer` | the deck session, the slide canvas widget and the read-only viewer apps |
| `typeslides-editor` | the editor (private) |

The design is in [docs/design/architecture.md](docs/design/architecture.md) (Korean).

## Build

```bash
python3 ../typecore/scripts/fetch-fonts.py --dest target/fonts   # the app font set TypeCORE's fonts/fonts.lock pins
cargo build --workspace
scripts/gates.sh
```

## License

MIT
