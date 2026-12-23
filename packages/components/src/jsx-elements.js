// Elements, and what makes them. An element is a plain object the host reads:
// `{ $$tc: "element", type, props, key, source, calls, items }`, `source` and `calls` positions
// (`./jsx-positions.js`). A function component runs at once and gives what it resolves to, so
// the tree the host reads holds registered components and the document's own components' calls,
// each holding what its design drew.
//
// A mistake does not stop the evaluation: an element type that is no component, and a library
// component refusing its props, become an error element `{ $$tc: "error", code, message,
// source }` where the element was written (an unknown type adds the `component` and `key`
// written), the host reports it as a diagnostic, and the rest of the document is still
// evaluated, so one run reports every mistake (`docs/design/agent-authoring.md`, the diagnostic
// record).
//
// What a run makes, a call of a component or a module, stays with it: when it runs again, what it
// makes alike is what it made then, the same object, and a component so called does not run. The
// engine is kept only while no module writes state another module's evaluation reads, so a call
// gives what it gave (`docs/design/architecture.md`, 「빠른 경로」).

import { designOf, generation, handed, takenAsWritten, taking } from "./jsx-designs.js";
import { callFrame, enterFrame, frame } from "./jsx-frames.js";
import {
  READ,
  changes,
  follow,
  hold,
  isElement,
  link,
  marked,
  nodeOf,
  refOf,
  shownOf,
} from "./jsx-links.js";
import { begin, enterRun, letGo, moduleRun, run, runOf, strays, tokenOf } from "./jsx-runs.js";
import { NOTHING, current, refresh, sought, stood } from "./jsx-taking.js";
import { plain, repeatable } from "./jsx-values.js";
import { REGISTERED } from "./registered.js";

// Elements made, calls among them, which the host reads as work.
let made = 0;

export function elementsMade() {
  return made;
}

export function error(code, message, source) {
  return { $$tc: "error", code, message, source };
}

// ---- The calls of each function

// The entries of the calls of each function, those gone looked for each time the list has
// doubled, never below this length.
const calls = new WeakMap();
const CALLS = 64;

function note(type, entry) {
  let list = calls.get(type);
  if (list === undefined) {
    list = { refs: [], room: CALLS };
    calls.set(type, list);
  }
  if (list.refs.length >= list.room) {
    list.refs = list.refs.filter((ref) => ref.deref()?.$$tcNode.call?.type === type);
    list.room = Math.max(CALLS, list.refs.length * 2);
  }
  list.refs.push(refOf(entry));
}

// The entries of the calls of the function `type`.
export function callsOf(type) {
  const out = [];
  for (const ref of calls.get(type)?.refs ?? []) {
    const entry = ref.deref();
    if (entry !== undefined && entry.$$tcNode.call?.type === type) {
      out.push(entry);
    }
  }
  return out;
}

// ---- Calls

// The type of an entry that copies the element it is given: what a design of the document draws,
// given its call's key, and an element another took the place of (`./jsx-relink.js`).
export const COPY = null;

// A call: what it was made of, the frame it was made in and the one it runs in, whether it can be
// made again where it stands (`kept`), the token its run is known by, what it made when it ran and
// under which generation, and what it gave (`from`).
export function callOf(type, own, key, at) {
  return {
    type,
    own,
    key,
    at,
    frame,
    inner: null,
    kept: repeatable(own),
    token: { ref: null },
    made: [],
    generation: NOTHING,
    from: null,
  };
}

// The modules that read an element outside every call: what a module made of what it read is made
// again only by running it.
const readers = new WeakMap();

export function readersOf(element) {
  return readers.get(element) ?? [];
}

// What `element` is now, asked by the document's code: a call that runs depends on it.
function read(element) {
  if (run !== strays) {
    refresh?.(element);
    if (run.outside) {
      const { module } = run.token;
      const known = readers.get(element);
      if (known === undefined) {
        readers.set(element, [module]);
      } else if (!known.includes(module)) {
        known.push(module);
      }
    } else if (run.reads === null) {
      run.reads = [element];
    } else if (run.reads[run.reads.length - 1] !== element) {
      run.reads.push(element);
    }
  }
  return element.$$tcNode.shown;
}

// What an element that can change where it stands, or holds one that can, is read through.
const shownFields = {
  type: {
    get() {
      return read(this).type;
    },
    enumerable: true,
    configurable: true,
  },
  props: {
    get() {
      return read(this).props;
    },
    enumerable: true,
    configurable: true,
  },
  key: {
    get() {
      return read(this).key;
    },
    enumerable: true,
    configurable: true,
  },
};

// Has `element` read through `shownFields` from now on.
function noted(element) {
  const node = nodeOf(element);
  if (node.shown === null) {
    node.shown = { type: element.type, props: element.props, key: element.key };
    Object.defineProperties(element, shownFields);
  }
}

// Notes from now on who reads the elements `value`, what a call is given, holds at any depth and
// a module can put others in the place of.
function give(value, since) {
  if (typeof value !== "object" || value === null) {
    return;
  }
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) {
      give(value[i], since);
    }
  } else if (value.$$tcMemo !== undefined) {
    if (changes(value, since)) {
      noted(value);
    }
  } else if (value.$$tc === undefined && plain(value)) {
    for (const name in value) {
      give(value[name], since);
    }
  }
}

// `from`, what a call at `at` with `key` gave, as it stands where the call is: with the call's
// key where it has none and, made without a position, at the call's. The call it then stands at is
// no longer a call it was built in, and the callbacks around that call are its own.
function standing(from, key, at) {
  const { type, props, key: own } = shownOf(from);
  const placed = from.source === null && at !== null;
  const moved = placed && from.calls.length > 0 && from.calls[0] === at;
  return {
    shown: { type, props, key: own ?? key },
    source: from.source ?? at,
    calls: moved ? from.calls.slice(1) : from.calls,
    items: moved ? from.items.slice(1) : from.items,
  };
}

// What the element of `call` is, once the call gave `call.from`: what the design drew as the
// children of the call as written, or what the function gave standing at the call.
function stands(call) {
  return typeof call.type === "string"
    ? {
        shown: { type: call.type, props: call.from, key: call.key },
        source: call.at,
        calls: call.frame.calls,
        items: call.frame.items,
      }
    : standing(call.from, call.key, call.at);
}

// Whether what `call` gave stands as an element.
export function givesElement(call) {
  return typeof call.type === "string" ? call.from.$$tc === undefined : isElement(call.from);
}

// Makes the element of `entry` what its call gives now.
export function restand(entry) {
  const node = nodeOf(entry);
  const { shown, source, calls, items } = stands(node.call);
  if (node.shown === null) {
    Object.defineProperties(entry, shownFields);
  }
  node.shown = shown;
  entry.source = source;
  entry.calls = calls;
  entry.items = items;
}

// Runs `call` in its frame, notes what it gives and answers the elements of calls it read. What it
// makes alike what `was` holds, made under the generation `under`, is taken from there, and the
// rest of `was` let go.
function ran(call, was, under) {
  const now = runOf(call.token, was, under === generation, false);
  const outerFrame = enterFrame(call.inner);
  const outerRun = enterRun(now);
  made += 1;
  try {
    call.from = given(call);
  } finally {
    enterFrame(outerFrame);
    enterRun(outerRun);
    call.made = now.made;
    call.generation = generation;
    letGo(was);
  }
  return now.reads;
}

// What `call` gives: for a component's name the props its element takes, what the design drew as
// its children, or the error element that stands in its place.
function given(call) {
  const { type, own, key, at } = call;
  if (type === COPY) {
    return own;
  }
  if (typeof type === "function") {
    return type(own);
  }
  const { ofDocument, name, design } = designOf(type, own);
  let children;
  if (ofDocument) {
    children = design === null ? null : design.draw(handed(own, design));
    // A drawing of one element takes the call's key.
    if (key !== null && isElement(children) && shownOf(children).key === null) {
      children = entryOf(COPY, children, key, null);
    }
  } else {
    try {
      children = design.draw(taking(own, design));
    } catch (e) {
      // What the engine has no memory left for is no fault of the call's.
      if (e instanceof InternalError) {
        throw e;
      }
      return error("library-invalid", `<${type}> design ${name} threw: ${e}`, at);
    }
  }
  return { ...own, children };
}

// Links `entry`, the entry of `call`, to what it stands as or draws and to what the call read
// (`reads`).
function connect(entry, call, reads, since) {
  if (typeof call.type === "string") {
    if (givesElement(call)) {
      hold(entry, call.from.children, since);
    }
  } else if (givesElement(call)) {
    follow(entry, call.from, since);
  }
  for (const element of reads ?? []) {
    link(element, entry, READ);
  }
}

// Runs the call of `entry` again where it stands, of the function its own stands for now.
export function again(entry) {
  const node = entry.$$tcNode;
  const { call } = node;
  if (typeof call.type === "function") {
    call.type = current(call.type);
  }
  const reads = ran(call, call.made, call.generation);
  node.turn += 1;
  connect(entry, call, reads, Infinity);
  if (typeof call.type === "function") {
    note(call.type, entry);
  }
}

// Makes `entry`, an element the module `name` exported, stand as `from`, the one the module exports
// now.
export function standIn(entry, from, name) {
  const node = nodeOf(entry);
  node.call = callOf(COPY, from, null, null);
  node.call.from = from;
  node.made = tokenOf(name);
  node.turn += 1;
  restand(entry);
  connect(entry, node.call, null, Infinity);
}

// ---- Making elements

// What an entry gives where it was called: itself, or what the call it records gave.
function valueOf(entry) {
  return entry.$$tc === undefined ? entry.$$tcNode.call.from : entry;
}

// The element of `type` written with `own` and `key` at `at`, or what the function `type` gives:
// what stands there from the last run when it is made alike, else made now.
export function entryOf(type, own, key, at) {
  const now = typeof type === "function" ? current(type) : type;
  const here = run;
  let before = NOTHING;
  if (here.open) {
    const place = sought(here, now, own, key, at);
    if (place !== NOTHING) {
      const entry = here.was[place];
      here.was[place] = null;
      here.next = place + 1;
      if (entry.$$tcNode !== undefined) {
        entry.$$tcNode.made = here.token;
      }
      here.made.push(entry);
      return valueOf(entry);
    }
    before = stood;
  }
  if (typeof now === "string") {
    if (takenAsWritten(now)) {
      return writtenAs(here, now, own, key, at);
    }
    if (designOf(now, own) === null) {
      return REGISTERED.has(now) ? writtenAs(here, now, own, key, at) : unknown(now, key, at);
    }
  } else if (typeof now !== "function" && now !== COPY) {
    return unknown(String(now), key, at);
  }
  return called(here, now, own, key, at, before);
}

function unknown(name, key, at) {
  made += 1;
  return {
    ...error("component-unknown", `<${name}> is not a TypeSlides component`, at),
    component: name,
    key,
  };
}

function writtenAs(here, type, own, key, at) {
  made += 1;
  const out = marked(
    { $$tc: "element", type, props: own, key, source: at, calls: frame.calls, items: frame.items },
    here.outside,
  );
  hold(out, own.children, here.since);
  if (out.$$tcNode !== undefined) {
    noted(out);
    out.$$tcNode.made = here.token;
  }
  here.made?.push(out);
  return out;
}

// Makes a call. The one that stood there, at the place `before` in what the run made last, gives
// it the frame it ran in and what it made, and is let go.
function called(here, type, own, key, at, before) {
  const call = callOf(type, own, key, at);
  let was = [];
  let under = NOTHING;
  if (before !== NOTHING) {
    const last = here.was[before].$$tcNode.call;
    call.inner = last.inner;
    was = last.made;
    under = last.generation;
    last.made = [];
    letGo([here.was[before]]);
    here.was[before] = null;
    here.next = before + 1;
  } else {
    call.inner = callFrame(at);
  }
  give(own, here.since);
  const reads = ran(call, was, under);
  const element = givesElement(call);
  if (element && refresh !== null && typeof type !== "string") {
    refresh(call.from);
  }
  const entry = element
    ? marked({ $$tc: "element", source: null, calls: null, items: null }, here.outside)
    : {};
  const node = nodeOf(entry);
  node.call = call;
  node.made = here.token;
  call.token.ref = refOf(entry);
  if (element) {
    restand(entry);
  }
  connect(entry, call, reads, here.since);
  if (typeof type === "function") {
    note(type, entry);
  }
  here.made?.push(entry);
  return valueOf(entry);
}

// ---- The document

// The document `value`, the entry module's default export, stands for: an element, or what a
// function gives, its call kept as any other's.
export function documentOf(value) {
  if (typeof value !== "function") {
    return value;
  }
  moduleRun(null);
  try {
    return entryOf(value, undefined, null, null);
  } finally {
    begin();
  }
}
