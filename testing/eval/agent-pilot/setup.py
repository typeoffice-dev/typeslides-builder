#!/usr/bin/env python3
"""Lays out the agent-run authoring pilot: one folder per task with its starting deck, the
condition A material (the authoring guide and the cards its index names) and PROMPT.md."""

import json
import os
import subprocess
import sys

if len(sys.argv) != 3:
    sys.exit("setup.py <guide.md> <pilot folder>")
GUIDE = sys.argv[1]  # packages/components/catalog/guide.md of the checkout typeslides was built from
PILOT = os.path.abspath(sys.argv[2])
CLI = os.path.join(PILOT, "bin", "typeslides")
TYPESLIDES_EVAL = os.path.join(PILOT, "scorer", "typeslides-eval")

TASKS = [
    "cover/ko/new", "agenda/en/new", "bullets-long/ja/new",
    "picture/zh-Hans/standard", "chart-pie/mixed/standard", "timeline-8/ko/standard",
    "table/en/quarterly", "chart-bar/zh-Hant/quarterly", "procedure/ja/quarterly",
    "comparison/mixed/imported", "metrics-4/zh-Hans/imported", "bullets-two-level/zh-Hant/imported",
]


def run(*args):
    out = subprocess.run(args, capture_output=True, text=True)
    if out.returncode != 0:
        sys.exit(f"{' '.join(args)}: {out.stderr}")
    return out.stdout


def index_names(guide):
    """The component names of the guide's Index section."""
    names, inside = [], False
    for line in guide.splitlines():
        if line.startswith("## "):
            inside = line == "## Index"
        elif inside and line.startswith("- "):
            names.append(line[2:].split(":", 1)[0])
    return names


PROMPT = """# Authoring task `{task}`

You are the author in a TypeSlides authoring evaluation. TypeSlides decks are written in TSX
with a fixed set of components and exported as PowerPoint files. Your task folder is

    {dir}

and everything you need is in it. Read `guide.md` first.

## The task

The text below is word for word what the evaluation tells a model through the API. That run ends
by calling a `finish` tool; here there is none, so where it says "call finish", reply `done`
instead and stop.

````text
{instruction}
````

## What you are given

| Path | What it is |
| --- | --- |
| `guide.md` | The authoring guide: its rules, the index of components and their types. A run through the API gets it as its system prompt |
| `cards/<Component>.json` | One card per component the guide's index names, as the `get_component` tool returns it: intent, when to use it, child rules, props, example. Read a card when you need a component's props |
| `deck/` | The deck to change. Its entry is `deck/deck.tsx`; slides are modules under `deck/slides/` |

## Tools

Run these from any folder; each takes the deck folder and prints its answer.

| Command | Answers | Stands in for the run's tool |
| --- | --- | --- |
| `{cli} check {dir}/deck [--fix]` | Every diagnostic of the deck; exits 1 when one is an error. `--fix` first applies and writes each safe fix | `check` |
| `{cli} describe {dir}/deck` | Slide size, themes, masters, slide layouts with their placeholders, slides | `describe_deck` |
| `{cli} layout {dir}/deck` | Where the layout put each element, its lines and overflow | `layout` |
| `{cli} catalog patterns <words> --limit 3` | The three slide patterns nearest the words: intent, TSX, the slide layout they need, capacity per slot | `search_patterns` |
| `{cli} catalog search <words>` | The components nearest the words | `search_components` |
| `{cli} catalog show <Component> [--page <n>]` | A component's card (the files under `cards/` are page 1) | `get_component` |
| `{cli} render {dir}/deck --out {dir}/renders --format png` | `renders/slide-<n>.png` for every slide; open the one you want to look at | `render` |
| `{cli} export {dir}/deck {dir}/out/deck.pptx` | The deck as a PowerPoint file, or the error that refuses it | |

Add `--json` to `check`, `describe`, `layout` and `catalog` for the JSON the run's tools return.

## Rules

- Change only files inside `deck/`: edit them with your file tools, and create new slide
  modules there. Write renders only into `renders/` and exports only into `out/`.
- Read nothing outside this task folder and run nothing but `{cli}`: not the TypeSlides
  sources or packages, not another task's folder, not the scorer.
- A new slide goes at the end of the deck: import its module in `deck/deck.tsx` after the last
  import and place it last inside the deck's last `Section` (a deck that has sections takes no
  slide outside them). The run's `write_module` tool made these two edits itself.
- Through the API, an edit was kept only when the deck had no mistake it did not have before,
  and the answer named what refused it; a kept edit also had the safe fixes of the
  diagnostics it opened applied with it. Here nothing refuses a write, so after every change
  run `{cli} check {dir}/deck --fix`, which applies and writes each safe fix and prints what is
  left, and fix every error it reports before the next change.
- When the slide is in the deck and `check` reports no error, reply `done` and stop.
"""


def main():
    guide = open(GUIDE, encoding="utf-8").read()
    names = index_names(guide)
    for task in TASKS:
        kind, language, deck = task.split("/")
        d = os.path.join(PILOT, task.replace("/", "-"))
        if os.path.exists(d):
            sys.exit(f"{d}: exists; remove it to lay it out again")
        os.makedirs(os.path.join(d, "cards"))
        os.makedirs(os.path.join(d, "renders"))
        os.makedirs(os.path.join(d, "out"))
        run(TYPESLIDES_EVAL, "start-deck", deck, os.path.join(d, "deck"))
        with open(os.path.join(d, "guide.md"), "w", encoding="utf-8") as f:
            f.write(guide)
        for name in names:
            card = run(SG, "catalog", "show", name, "--json")
            with open(os.path.join(d, "cards", f"{name}.json"), "w", encoding="utf-8") as f:
                f.write(card)
        with open(os.path.join(d, "TASK"), "w") as f:
            f.write(task + "\n")
        instruction = run(TYPESLIDES_EVAL, "instruction", task).rstrip("\n")
        with open(os.path.join(d, "PROMPT.md"), "w", encoding="utf-8") as f:
            f.write(PROMPT.format(task=task, dir=d, cli=CLI, instruction=instruction))
        print(d)


main()
