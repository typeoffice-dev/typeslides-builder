# Language server cases

Each folder is one case of the language server protocol check
(`crates/typeslides-lsp/tests/lsp_cases.rs`). A case is the quarterly deck
(`testing/decks/quarterly`) with the files under `files/` put over it, and `case.json`:

| Key | Meaning |
| --- | --- |
| `file` | The deck path of the file the requests are about; it is opened in the server |
| `initialization` | The client's initialization options (`reportTypeExpressible`, `inlayHints`) |
| `locale` | The client's language (`initialize`'s `locale`), which the server makes its own words in; English without it |
| `requests` | What is asked, in order: `completion`, `hover` and `definition` at the caret, `diagnostics` and `inlayHints` over the file, `fixes` |

The caret is written `/*|*/` in the file and taken out before the file is opened. Every
answer is compared with `expected.json`, URIs written from the deck folder (`deck:`).
`fixes` resolves each quick fix of the file's diagnostics, applies its edit, waits for the
build and checks that the diagnostic it was offered for is gone.

Record a new or changed case with `TYPECORE_LSP_RECORD=1 cargo nextest run -p
typeslides-lang lsp_cases::`, then read the `expected.json` diff before committing it.
