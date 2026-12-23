// Runs: what a call of a component or a module makes stays with it, in the order it was made, so
// that when it runs again what it makes alike is what it made then (`./jsx-elements.js`).

import { generation } from "./jsx-designs.js";
import { markNow } from "./jsx-links.js";
import { stated } from "./jsx-positions.js";

// What an entry's node says it was made in once it is let go: no run.
export const LET_GO = { ref: null };

// A run of a call or a module: `made`, what it made so far, in order; `was`, what it made when it
// last ran, `null` at the place of each entry it took again; `next`, the place in `was` after the
// last one taken; `places`, the places of `was` by position, once an element is not the next one;
// `open`, whether `was` can be taken from; `token`, which names the entry of the call (`ref`) or the
// module (`module`); `reads`, the elements of calls it read; `outside` and `since`, for the marks
// and links of what it makes (`./jsx-links.js`).
export function runOf(token, was, open, outside) {
  return {
    token,
    made: [],
    was,
    next: 0,
    places: null,
    open: open && was !== null && was.length > 0,
    reads: null,
    outside,
    since: outside ? markNow() : Infinity,
  };
}

// The run of what no run is known to make: it keeps nothing.
export const strays = { ...runOf(null, null, false, true), made: null, since: Infinity };
export let run = strays;

// Has what is made from now on be made by `inner`; answers the run that made it until then.
export function enterRun(inner) {
  const outer = run;
  run = inner;
  return outer;
}

// The last run of each module, by name, the document's own function by `null`, and the runs
// whose `was` is still to be let go.
const modules = new Map();
let rerun = [];

// Starts the run of the module `name`, the elements made outside every call from now on.
export function moduleRun(name) {
  const last = modules.get(name);
  let was = null;
  if (last !== undefined) {
    was = last.run.was === null ? last.run.made : last.run.was.concat(last.run.made);
  }
  const open = last !== undefined && last.generation === generation;
  run = runOf({ ref: null, module: name }, was, open, true);
  modules.set(name, { run, generation });
  if (was !== null) {
    rerun.push(run);
  }
}

// The positions of the elements written in the module `name`, in order (`./jsx-positions.js`).
// A module states them first of all, so what it makes from then on is known to be its own.
export function positionsOf(name, numbers) {
  moduleRun(name);
  return stated(name, numbers);
}

// The token of the last run of the module `name`.
export function tokenOf(name) {
  return modules.get(name).run.token;
}

// What the module `name` made when it last ran and has not made again, where it ran again since
// the last evaluation ended.
export function leftOf(name) {
  return modules.get(name)?.run.was ?? null;
}

// Starts an evaluation: what is made before a module states its positions is no module's.
export function begin() {
  run = strays;
}

// Lets go what the modules run again made before and not again.
export function endRuns() {
  const ended = rerun;
  rerun = [];
  run = strays;
  for (const now of ended) {
    letGo(now.was);
    now.was = null;
    now.places = null;
  }
}

// The marks of the elements that are no longer what the host read of them: changed where they
// stand, or let go.
let replaced = [];

export function replace(element) {
  replaced.push(element.$$tcMemo);
}

export function takeReplaced() {
  const out = replaced;
  replaced = [];
  return out;
}

// Lets go `entries`, what a run made and did not make again, with what their calls made: nothing
// they held is told of again.
export function letGo(entries) {
  for (let i = 0; i < entries.length; i++) {
    const entry = entries[i];
    if (entry === null) {
      continue;
    }
    if (entry.$$tcMemo !== undefined) {
      replaced.push(entry.$$tcMemo);
    }
    const node = entry.$$tcNode;
    if (node !== undefined) {
      const { call } = node;
      node.turn += 1;
      node.made = LET_GO;
      node.call = null;
      if (call !== null) {
        letGo(call.made);
      }
    }
  }
}
