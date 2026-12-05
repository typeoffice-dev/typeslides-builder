# TypeSlides for VS Code

Starts `typeslides lsp`, the TypeSlides language server, for the TSX and TS files of every deck
folder (a folder holding `deck.tsx`). It runs beside tsserver, which keeps prop names,
enumerations, units and type errors; `typeslides lsp` adds the children a position takes, the
values the deck gives a prop (slide layout ids, placeholders, keys, theme colors and
fonts), the build's diagnostics and their fixes, each element's box and lines, and
definitions and renames of slide layout ids and keys.

| Setting | Meaning |
| --- | --- |
| `typeslides.path` | The `typeslides` executable; the one bundled under `bin/<platform>-<arch>/` when empty |
| `typeslides.fonts` | The app font set folder (`TYPECORE_FONTS`); text is measured by estimate without it |
| `typeslides.reportTypeExpressible` | Also show the diagnostics tsserver already reports (off) |
| `typeslides.inlayHints.frames` | Show each element's box and lines after its opening tag (on) |

A key left unset under `typeslides.` is read from `slideglance.` for one release, with a warning
that names the setting to rename.

| Command | What it does |
| --- | --- |
| TypeSlides: Render Slide | Draws the slide the caret is in (or the code lens's slide) in a panel |
| TypeSlides: Show Layout Report | Opens the slide's layout report as JSON |
| TypeSlides: Write .typeslides/deck.d.ts | Runs `typeslides types` for the deck of the active file |

The extension is a package of the repository's pnpm workspace: run `pnpm install` at the
repository root, then `pnpm --filter typeslides run check` to type-check it. `pnpm --filter
typeslides test` opens a VS Code window on a copy of `testing/decks/quarterly` and runs the tests
under `src/test` against `typeslides lsp`; it uses the `typeslides` named by `TYPESLIDES_CLI`, or the repository's
debug build (`cargo build -p typeslides-cli`) when that is unset. CI runs it under `xvfb-run`.
