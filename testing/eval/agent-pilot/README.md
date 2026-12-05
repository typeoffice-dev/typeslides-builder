# Agent-run authoring pilot

The authoring evaluation run with Claude Code agents as the authors instead of `typeslides-eval run` against
the API. Each task is solved by a fresh agent that sees only its task folder; the folder is scored
by `typeslides-eval score-deck`, the scorer an API run uses, with the task's acceptance.

Lay out a pilot folder outside the repository:

```sh
P=<pilot folder>
cargo build --release -p typeslides-cli -p typeslides-eval
mkdir -p "$P/bin" "$P/scorer"
cp target/release/typeslides "$P/bin/typeslides.bin"
printf '#!/bin/sh\nexport TYPECORE_FONTS=%s\nexec "$(dirname "$0")/typeslides.bin" "$@"\n' "$TYPECORE_FONTS" > "$P/bin/typeslides"
chmod +x "$P/bin/typeslides"
cp target/release/typeslides-eval "$P/scorer/typeslides-eval"
python3 testing/eval/agent-pilot/setup.py packages/components/catalog/guide.md "$P"
```

`setup.py` writes one folder per task (the twelve tasks it names: every language twice, twelve
kinds, the four starting decks) with the starting deck, the guide, the cards the guide's index
names, `TASK` and `PROMPT.md`. Give each author agent its folder's `PROMPT.md` and nothing else.
`typeslides-eval` reads `tasks.json` and the starting decks from the checkout it was built in, so keep that
checkout for the whole pilot.

Score finished folders, one line per task and `<task-dir>/score.json`:

```sh
testing/eval/agent-pilot/score.sh "$P" "$P"/*-*/
```

The pilot cannot produce first-write acceptance, repairs or context tokens (they are null, not zero);
an author's writes are not refused as `apply_edit` refuses them, so `PROMPT.md` asks for
`typeslides check --fix` after every change; nothing mechanical keeps an author inside its folder.
