# Authoring evaluation

The evaluation of `docs/design/agent-authoring.md` (「작성 평가」 and 「기계 검사」): the score is the
number of mistakes that reach the output, counted by the same check, layout report and round trip
`typeslides` runs.

| Path | Holds |
| --- | --- |
| `tasks/tasks.json` | Every slide kind in every language with its strings and numbers fixed, and the starting decks (`new`, `standard` 4:3, `quarterly`, `imported`) |
| `decks/` | The starting decks on the default master, their slides in one section |
| `mistakes/<code>.json` | For every diagnostic code, a broken form that reports it and a fixed form that does not, as edits to a starting deck |
| `sessions/` | Recorded sessions: edits in the order they were made, each with whether `apply_edit` kept it and the codes that refused it |
| `units/lengths.ts` | The unit differential's cases with tsc's verdicts (`@ts-expect-error` where tsc refuses a `Length`) |
| `src/` | The corpus reader, replay, scorer, runner and `typeslides-eval` |

## What one edit does

The runner, the replay and the scorer hold the deck as edit mode does, in a `LiveDeck`
(`typeslides-lang`): an edit is checked by one incremental build told the files the edit
changes (the memo writes again only the slides those files reach and takes the rest from the
build before), and one more when safe fixes are applied; the deck before the edit is the run
kept from the last one. Judging each safe fix, the deck context, the layout report and `check`
still run in full. The replay checks every edit against the same edit checked by full rebuilds.

The registry takes the expansion of each grandchild of the deck's root from the build before
when the node is the one it expanded there, and a slide directly under the `Presentation` is no
grandchild, so the starting decks keep their slides in a `Section`. An edit to one slide then
expands that slide and takes the expansion of every other slide and of the master's shapes and
layouts; an edit that writes a line of `deck.tsx`, such as the import of a slide the run adds,
moves the position of every node after it and expands every slide again. A slide a run adds
goes at the end of the deck's last section, because a deck that has sections takes no slide
outside them.

## Checks that cost nothing

`cargo nextest run -p typeslides-eval` (with `TYPECORE_FONTS` set) runs, in CI with the
workspace:

- `mistakes`: one trial per corpus entry and one per entry's safe fixes, and every code has an entry
- `sessions`: every session replays with the same verdicts and ends with no new mistake; every state
  it passes builds incrementally as in full; the starting decks keep their slides in a section, and
  each edit of a session that leaves `deck.tsx` alone expands the one slide it changes and takes
  every other expansion from the build before (the `Work` counters `subtrees_expanded` and
  `subtrees_reused`); the first step, whose import line moves every call under it, and a comment
  line on top of `deck.tsx` take every other expansion where it stands now (`subtrees_moved`) and
  expand only a slide they add; a deck whose picture alone changes builds incrementally
  as in full when the analyser is told so, and an analyser told nothing changed is caught (the memo
  finds a changed module by its hash, so only a file that is no module can show a memo that reuses
  what it must rebuild)
- `score`, `runner`: the metrics over recorded runs, and the agent loop against a canned model
- `units`: the unit parser against tsc's verdicts, but for the decisions the test lists

CI's `components` job type-checks `decks/*` and `units/` with tsc.

## A run that calls the API

A run spends money and is started by hand, never by CI:

```sh
export ANTHROPIC_API_KEY=...        # read when each request is sent, never written
cargo run --release -p typeslides-eval --bin typeslides-eval -- run \
  --task agenda/ko/new --condition A --model claude-opus-5-5 \
  --budget-usd 2 --out target/eval-runs
```

| Option | Meaning |
| --- | --- |
| `--condition` | `A` (guide and tools), `B` (TSX with tsc and `typeslides export` errors; needs `--tsc packages/components/node_modules/.bin/tsc`), `C` (structured output per slide pattern), `A+S` (`A` with the authoring skill: `--skill <file> --skill-commit <sha>`) |
| `--budget-usd` | Dollars the run may spend; it stops at the first turn that reaches it |
| `--effort`, `--max-turns` | `output_config.effort` (`high` by default) and the turn limit (40) |
| `--cli` | The `typeslides` binary, which gives condition `A` a render tool |
| `--no-fallbacks` | Leave out `fallbacks: "default"` |

The run writes `<task>.run.json` (the session, usage, why it stopped, the cost),
`<task>.transcript.json` and `<task>.score.json`: the mistakes that reached the output, the
session's metrics and the task's acceptance, judged by the check `score-deck` uses (below), so a
run through the API and a deck folder report the same acceptance. `typeslides-eval score <run.json>` scores a run again,
`typeslides-eval replay <session.json>` replays a session, `typeslides-eval tasks` lists the tasks.

## A deck finished outside the runner

An author that is not the runner's model (a coding agent given a deck folder and `typeslides`) records
no session, so its deck is scored as a folder:

| Command | Does |
| --- | --- |
| `typeslides-eval start-deck <deck> <folder>` | Writes a starting deck's files into a new or empty folder, `imported` exported and imported as the runner makes it, with the pictures the tasks name (`media/photo.png`; the export leaves out what no slide uses) |
| `typeslides-eval instruction <task>` | Prints what a run tells the model |
| `typeslides-eval score-deck <task> <folder> [--out <score.json>]` | Scores the folder as a run's last deck and judges the task done (below). Prints one line; the JSON holds the score and the acceptance, its session metrics (first-write acceptance, repairs, context tokens) empty |

The task is done when the deck holds one slide more than the starting deck and the last slide
shows what the task fixes: every string and number, as many times as the task lists it (a string
in a paragraph, a table cell or a chart's series; a value listed three times shown twice is
short by one), a `picture` as a picture element showing that file's image, and the cells a
`merge` joins as one cell spanning them, holding the merge's `value`.

A session of a checked condition can be committed under `sessions/` for CI to replay.
