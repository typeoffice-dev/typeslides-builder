// Making calls again where they stand. When modules ran again without the modules importing them,
// the functions they export take the place of those they exported before: each call of one runs
// again and its element becomes what the function gives now, and each element they exported
// becomes the one they export now, so the document is what running the importers again would
// give (`docs/design/architecture.md`, 「빠른 경로」). What changes is reached from the calls through
// what holds them (`./jsx-links.js`), so the work is what the change reaches.

import { generation } from "./jsx-designs.js";
import {
  COPY,
  again,
  callsOf,
  elementsMade,
  givesElement,
  readersOf,
  restand,
  standIn,
} from "./jsx-elements.js";
import { FROM, MADE, READ, holdersOf, isElement, nodeOf } from "./jsx-links.js";
import { LET_GO, begin, endRuns, leftOf, replace } from "./jsx-runs.js";
import { refreshing, standFor } from "./jsx-taking.js";
import { same } from "./jsx-values.js";

// What became of an entry: nothing; it is another element than it was, or gives something else; or
// it cannot stand for its call, whose caller runs again. A list says which of its children changed,
// `[at, element, its own list]` each, no list for one that is another element.
const UNCHANGED = 0;
const REMADE = 1;
const GONE = 2;

// What a step of a relink answers: there is more to do; the tree is as it is to be; or it is, but
// for what some modules made, which run again (`unfinished`).
const MORE = 0;
const DONE = 1;
const UNFINISHED = 2;

// The work between two steps, in elements made and looked at.
const SHARE = 64;

// The entries a relink looked at to make calls again, and the links it followed to them, which
// the host reads as work.
let walked = 0;
let scanned = 0;

export function entriesWalked() {
  return walked;
}

export function linksScanned() {
  return scanned;
}

// The modules that ran again: `{ name, was, now, held }`, the exports of the instance before and
// of this one and, where a module importing it places what it exports, those of the instances such
// a module holds.
let modules = [];
// The document's components as an evaluation started.
let components = 0;

// Starts an evaluation.
export function start() {
  begin();
  modules = [];
  components = generation;
}

export function ranAgain(name, was, now, held) {
  modules.push({ name, was, now, held });
}

// The relink under way:
// - `touched`: what can change, each entry with the ones it holds that can, as `at, entry` pairs;
// - `done`: what became of each;
// - `standing`: the entries looked at whose call does not run again for its function's sake;
// - `swap`: the functions exported before by those exported now;
// - `stand`: the elements exported before, each with the one exported now (`by`) and the module;
// - `modules`: the modules that run again, for what they made cannot stand for what it is now.
let under = null;
let steps = null;

// Starts bringing the document of `root` to what the modules that ran again export; answers
// whether it can be, as far as it shows without running a call.
export function relink(root) {
  if (generation !== components || !isElement(root) || root.$$tcMemo === undefined) {
    return false;
  }
  const swap = new Map();
  const stand = new Map();
  if (!modules.every((module) => taken(module, swap, stand))) {
    return false;
  }
  modules = [];
  under = {
    touched: new Map(),
    done: new Map(),
    standing: new Set(),
    swap,
    stand,
    modules: new Set(),
  };
  steps = bring();
  return true;
}

export function step() {
  const { done, value } = steps.next();
  if (!done) {
    return MORE;
  }
  steps = null;
  return value;
}

// What the relink just done made of `root`: the changes of its children, or `null` for a root that
// is another element. `null` too where none was done.
export function changesOf(root) {
  if (under === null) {
    return null;
  }
  const change = under.done.get(root) ?? UNCHANGED;
  under = null;
  return change === REMADE ? null : change === UNCHANGED ? [] : change;
}

// The modules to run again, with those importing them, where the last step answered so.
export function unfinished() {
  const out = [...under.modules];
  under = null;
  return out;
}

// Notes which functions and elements a module that ran again exports in place of those before;
// answers whether what its importers use can take their place.
function taken({ name, was, now, held }, swap, stand) {
  for (const export_ of Object.keys(was)) {
    const before = was[export_];
    const after = now[export_];
    if (before === after) {
      continue;
    }
    if (typeof before === "function" && typeof after === "function") {
      swap.set(before, after);
    } else if (!(export_ in now) || namesComponent(before) || namesComponent(after)) {
      return false;
    }
  }
  const left = leftOf(name) ?? [];
  for (const placed of held ?? []) {
    for (const export_ of Object.keys(placed)) {
      const before = placed[export_];
      const after = now[export_];
      if (typeof before === "function" || standsAs(before) === after) {
        continue;
      }
      if (!isElement(before)) {
        if (!Object.is(before, after)) {
          return false;
        }
      } else if (isElement(after) && after.$$tcMemo !== undefined && isFree(before, left)) {
        stand.set(before, { by: after, name });
      } else {
        return false;
      }
    }
  }
  return true;
}

// Whether `element`, exported by a module that ran again, can take the place of another: not one
// still in use where the module made it or took it again, nor a copy the document's code made.
// `left` is what the module made before and has not taken.
function isFree(element, left) {
  return (
    left.includes(element) ||
    element.$$tcNode?.made === LET_GO ||
    standsAs(element) !== element
  );
}

// Whether `value` can name the component of an element.
function namesComponent(value) {
  return typeof value === "function" || typeof value === "string";
}

// The element `value`, one a module exported, stands as since the module ran again; `value` itself
// for any other.
function standsAs(value) {
  const node = isElement(value) ? value.$$tcNode : undefined;
  const call = node?.call ?? null;
  return call !== null && call.type === COPY && node.made.ref === null ? call.from : value;
}

function* bring() {
  const { touched, swap, stand } = under;
  let last = work();
  const due = () => {
    if (work() - last < SHARE) {
      return false;
    }
    last = work();
    return true;
  };
  // What the modules made before and not again holds nothing any more.
  endRuns();
  for (const was of swap.keys()) {
    for (const entry of callsOf(was)) {
      reach(entry);
      if (due()) {
        yield;
      }
    }
  }
  for (const was of stand.keys()) {
    reach(was);
    if (due()) {
      yield;
    }
  }
  // Each entry after the ones it holds.
  const order = [];
  const seen = new Set();
  for (const first of touched.keys()) {
    if (seen.has(first)) {
      continue;
    }
    seen.add(first);
    const path = [first];
    const places = [1];
    while (path.length > 0) {
      const top = path.length - 1;
      const child = touched.get(path[top])[places[top]];
      places[top] += 2;
      if (child === undefined) {
        order.push(path.pop());
        places.pop();
      } else if (!seen.has(child)) {
        seen.add(child);
        path.push(child);
        places.push(1);
        scanned += 1;
      }
      if (due()) {
        yield;
      }
    }
  }
  for (const [was, now] of swap) {
    standFor(was, now);
  }
  refreshing((element) => refreshed(element) !== GONE);
  for (const entry of order) {
    const change = refreshed(entry);
    if (change !== UNCHANGED && !isLetGo(entry)) {
      told(entry, change);
    }
    if (due()) {
      yield;
    }
  }
  refreshing(null);
  return under.modules.size === 0 ? DONE : UNFINISHED;
}

// Notes the modules that run again for what became of `entry`: the one that made it, where it
// cannot stand for its call, and those that read it.
function told(entry, change) {
  const { modules: run } = under;
  if (callerRuns(entry, change) && callerOf(entry) === undefined) {
    const { made } = entry.$$tcNode;
    if (made === null) {
      throw new Error("an element no module made cannot stand for its call");
    }
    run.add(made.module);
  }
  for (const module of readersOf(entry)) {
    run.add(module);
  }
}

function work() {
  return elementsMade() + walked + scanned;
}

// The entry of the call that made `entry`, if a call did.
function callerOf(entry) {
  return entry.$$tcNode.made?.ref?.deref();
}

function isLetGo(entry) {
  return entry.$$tcNode.made === LET_GO;
}

// Notes that `entry` can change, with all that holds it, however far.
function reach(entry) {
  const { touched } = under;
  if (touched.has(entry)) {
    return;
  }
  touched.set(entry, []);
  const rest = [entry];
  const held = (holder, at, child) => {
    scanned += 1;
    const others = touched.get(holder);
    if (others === undefined) {
      touched.set(holder, [at, child]);
      rest.push(holder);
    } else {
      others.push(at, child);
    }
  };
  while (rest.length > 0) {
    const child = rest.pop();
    for (const { ref, at } of holdersOf(nodeOf(child))) {
      held(ref.deref(), at, child);
    }
    const caller = callerOf(child);
    if (caller !== undefined) {
      held(caller, MADE, child);
    }
  }
}

// What became of `entry`, brought to what it is now.
function refreshed(entry) {
  const { touched, done } = under;
  const held = touched.get(entry);
  if (held === undefined) {
    return UNCHANGED;
  }
  settle(entry);
  if (!done.has(entry)) {
    walked += 1;
    const change = fromHeld(entry, held);
    note(entry, change);
  }
  return done.get(entry);
}

function note(entry, change) {
  under.done.set(entry, change);
  if (change !== UNCHANGED && change !== GONE && entry.$$tc !== undefined) {
    replace(entry);
  }
}

// Brings `entry` to what it is now where that does not come from what it holds: once the call that
// made it does not run again for its function's sake, its own call does where its function was
// replaced.
function settle(entry) {
  const { touched, done, standing, swap, stand } = under;
  if (done.has(entry) || standing.has(entry)) {
    return;
  }
  const now = stand.get(entry);
  if (now !== undefined) {
    refreshed(now.by);
    standIn(entry, now.by, now.name);
    note(entry, REMADE);
    return;
  }
  const caller = callerOf(entry);
  if (caller !== undefined && touched.has(caller)) {
    settle(caller);
    if (done.has(entry)) {
      return;
    }
  }
  if (isLetGo(entry)) {
    note(entry, GONE);
    return;
  }
  standing.add(entry);
  const { call } = entry.$$tcNode;
  if (call !== null && swap.has(call.type)) {
    note(entry, ranAgainAt(entry));
  }
}

// Whether the caller of `entry` has to run again for what became of it: nothing holds the record
// of a call that gave no element, and an element that cannot stand for its call is made anew.
function callerRuns(entry, change) {
  return change === GONE || (change !== UNCHANGED && entry.$$tc === undefined);
}

// What became of `entry` for what it holds.
function fromHeld(entry, held) {
  const { call } = entry.$$tcNode;
  if (call !== null) {
    for (let i = 0; i < held.length; i += 2) {
      const at = held[i];
      const child = held[i + 1];
      if (at === MADE ? callerRuns(child, refreshed(child)) : at === READ && refreshed(child) !== UNCHANGED) {
        return ranAgainAt(entry);
      }
    }
    if (entry.$$tc === undefined) {
      return UNCHANGED;
    }
    if (typeof call.type !== "string") {
      return follows(entry, call);
    }
  }
  return nested(held);
}

// What became of `entry`, which stands as what its call gave does.
function follows(entry, call) {
  const change = refreshed(call.from);
  if (change === REMADE) {
    restand(entry);
  }
  return change;
}

// The changes of the children an entry holds, in order.
function nested(held) {
  const changes = [];
  let last = FROM;
  let ordered = true;
  for (let i = 0; i < held.length; i += 2) {
    const at = held[i];
    if (at < 0) {
      continue;
    }
    const child = held[i + 1];
    const change = refreshed(child);
    if (change === GONE) {
      return GONE;
    }
    if (change !== UNCHANGED) {
      changes.push([at, child, change === REMADE ? undefined : change]);
      ordered &&= last < at;
      last = at;
    }
  }
  if (changes.length === 0) {
    return UNCHANGED;
  }
  return ordered ? changes : changes.sort((a, b) => a[0] - b[0]);
}

// Runs the call of `entry` again and answers what became of the entry.
function ranAgainAt(entry) {
  const { call } = entry.$$tcNode;
  if (!call.kept) {
    return GONE;
  }
  walked += 1;
  const { from } = call;
  const gave = givesElement(call);
  try {
    again(entry);
  } catch (e) {
    if (e instanceof InternalError) {
      throw e;
    }
    // Its caller, run again, may not make the call any more; one that does throws this itself.
    call.kept = false;
    return GONE;
  }
  if (givesElement(call) !== gave) {
    // What stands there is no element any more, or is one now.
    call.kept = false;
    return GONE;
  }
  if (!gave) {
    return same(from, call.from) ? UNCHANGED : REMADE;
  }
  if (typeof call.type === "string") {
    if (same(from.children, call.from.children)) {
      return nested(under.touched.get(entry));
    }
  } else if (from === call.from) {
    return follows(entry, call);
  } else {
    refreshed(call.from);
  }
  restand(entry);
  return REMADE;
}
