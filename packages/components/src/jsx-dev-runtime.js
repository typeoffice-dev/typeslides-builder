// The JSX runtime decks compile against. An element is a plain object the host reads:
// `{ $$tc: "element", type, props, key, source, calls, items }`. A function component runs
// at once and returns what it resolves to, so the tree the host reads holds registered
// components and the deck's own components' calls, each holding what its design drew.
//
// A mistake does not stop the evaluation: an element type that is no component, and a
// library component refusing its props, become an error element
// `{ $$tc: "error", code, message, source }` where the element was written (an unknown
// type adds the `component` and `key` written), the host reports it as a diagnostic, and
// the rest of the deck is still evaluated, so one run reports every mistake (`docs/design/agent-authoring.md`, the diagnostic record).

import { REGISTERED } from "./registered.js";
import { ALIASES, DESIGNS } from "@typeslides/library/designs.js";

export const Fragment = Symbol.for("typeslides.fragment");

// The prop the source transform gives every element with the end of its range.
const END = "__tcEnd";

// The function component calls and `map` callbacks running now, outermost first: a call
// is `{ at }`, its position, and a callback `{ index }`, the index of its item.
const frames = [];

// `map` runs its callback in a frame, so an element written in the callback records which
// item it was built from and `literal_of` in typeslides-author reaches a literal written
// in that item (`docs/design/architecture.md`, 「저작」). Everything else `map` does is the
// engine's.
const arrayMap = Array.prototype.map;
Object.defineProperty(Array.prototype, "map", {
  value: function map(callback) {
    const thisArg = arguments[1];
    if (typeof callback !== "function") {
      return arrayMap.call(this, callback, thisArg);
    }
    return arrayMap.call(this, (value, index, array) => {
      frames.push({ index });
      try {
        return callback.call(thisArg, value, index, array);
      } finally {
        frames.pop();
      }
    });
  },
  writable: true,
  enumerable: false,
  configurable: true,
});

// The positions of the calls an element is built in, innermost first, and the item indexes
// of the callbacks, innermost first, grouped by site: the element's own, then each call's.
function stack() {
  const calls = [];
  const items = [[]];
  for (let i = frames.length - 1; i >= 0; i--) {
    const frame = frames[i];
    if (!("at" in frame)) {
      items[items.length - 1].push(frame.index);
    } else if (frame.at !== null) {
      calls.push(frame.at);
      items.push([]);
    }
  }
  return { calls, items };
}

function located(source, end) {
  if (!source) {
    return null;
  }
  return Array.isArray(end)
    ? { ...source, endLineNumber: end[0], endColumnNumber: end[1] }
    : source;
}

function error(code, message, source) {
  return { $$tc: "error", code, message, source: source ?? null };
}

// Elements kept between evaluations of one engine. A module no edit reached keeps its
// instance, so its functions keep their identity; an element of the same type written with
// the same props, key and position, inside the same calls and callbacks, while the deck's
// components are the ones it was made with, is what it was then, the same object, and a
// function component so written is not run again (`docs/design/architecture.md`, 「빠른
// 경로」). The engine is kept only when no module writes state another module's evaluation
// reads, so a call gives what it gave. A child already kept stands in a key by its identity,
// so a key reads the element's own props alone. The elements of the evaluation running now
// and of the one before are kept, each marked with the identity the host takes its reading
// of again by (`$$tcMemo`).
let keptNow = { calls: new WeakMap(), tags: new Map() };
let keptBefore = keptNow;
let deckGeneration = 0;
// The functions called with props no key reads, whose calls are made but not kept.
const uncached = new WeakSet();
// The latest element each function call made, by function and call key, kept while the
// function lives: an element a module not run since holds stays in the tree after the
// evaluations that kept it go.
const madeBy = new WeakMap();

function note(type, k, out) {
  let calls = madeBy.get(type);
  if (!calls) {
    calls = new Map();
    madeBy.set(type, calls);
  }
  calls.set(k, out);
}
let nextMemo = 1;
// Elements made, function component calls among them, which the host reads as work.
let made = 0;
// Elements a relink walked to make calls again, which the host reads as work.
let walked = 0;
// Entries of lists of children a relink looked at, which the host reads as work.
let scanned = 0;

// A list of children at least this long is indexed by the marks its elements hold, so a relink
// looks at the entries that may hold a mark it seeks and passes over the others unread.
const INDEXED = 32;
// The index of each long list of children, `{ at, low, high, rest, plain }`: `at[j]`, in
// order, the place of an element whose marks lie between `low[j]` and `high[j]`, each range
// above the one before it, so the one entry of them holding a mark is found by halving;
// `rest`, in order, the places of the other entries a relink looks at every time (a nested
// list, an element no runtime call made, one whose range breaks the order); `plain`, whether
// the host reads the list entry for entry (`plain`).
const indexes = new WeakMap();
// The entries a relink put anew in each list it copied, `[place, was, now]` in order.
const putIn = new WeakMap();

// Whether the next element made starts an evaluation.
let starting = false;
// While calls are made again, the functions of the modules run again by the ones they replace.
let swapping = null;
// The function each function a relink replaced was replaced by. A module not run again since
// still calls the function it imported then, which stands for the one its module exports now.
const replacedBy = new WeakMap();

// The function `type` stands for now: itself, or the last of the functions that replaced it.
function current(type) {
  while (replacedBy.has(type)) {
    type = replacedBy.get(type);
  }
  return type;
}

// Starts an evaluation: the elements kept from the one before it stay, older ones go, once
// the evaluation makes an element. One that runs no module makes none and keeps every one.
globalThis.__tcEvaluation = function evaluation() {
  starting = true;
};

function start() {
  if (starting) {
    starting = false;
    keptBefore = keptNow;
    keptNow = { calls: new WeakMap(), tags: new Map() };
  }
}

// The elements made so far.
globalThis.__tcElementsMade = function elementsMade() {
  return made;
};

// The elements the relinks so far walked.
globalThis.__tcElementsWalked = function elementsWalked() {
  return walked;
};

// The entries of lists of children the relinks so far looked at.
globalThis.__tcEntriesScanned = function entriesScanned() {
  return scanned;
};

// A text naming `value` for an element's key, or `undefined` for a value no element can be
// keyed by (a function, a symbol, an object of a class).
function keyed(value) {
  switch (typeof value) {
    case "undefined":
      return "u";
    case "boolean":
      return value ? "t" : "f";
    case "number":
      return Object.is(value, -0) ? "n-0" : `n${value}`;
    case "string":
      return JSON.stringify(value);
    case "object": {
      if (value === null) {
        return "z";
      }
      if (typeof value.$$tcMemo === "number") {
        return `#${value.$$tcMemo}`;
      }
      if (Array.isArray(value)) {
        const parts = [];
        for (const item of value) {
          const k = keyed(item);
          if (k === undefined) {
            return undefined;
          }
          parts.push(k);
        }
        return `[${parts.join(",")}]`;
      }
      const proto = Object.getPrototypeOf(value);
      if (proto !== Object.prototype && proto !== null) {
        return undefined;
      }
      const parts = [];
      for (const name of Object.keys(value)) {
        const k = keyed(value[name]);
        if (k === undefined) {
          return undefined;
        }
        parts.push(`${JSON.stringify(name)}:${k}`);
      }
      return `{${parts.join(",")}}`;
    }
    default:
      return undefined;
  }
}

function keptIn(kept, type, k) {
  return typeof type === "function" ? kept.calls.get(type)?.get(k) : kept.tags.get(`${type}\u0000${k}`);
}

function keep(type, k, out) {
  if (typeof type === "function") {
    let calls = keptNow.calls.get(type);
    if (!calls) {
      calls = new Map();
      keptNow.calls.set(type, calls);
    }
    calls.set(k, out);
  } else {
    keptNow.tags.set(`${type}\u0000${k}`, out);
  }
}

// The deck's own components and its designs of library components, by tag
// (`docs/design/component-model.md`, library components and document components): each
// `{ default, designs }`, the default design `null` for a library contract's, and each design
// `{ draw, values, hidden, limits }`. The host's modules state them before a module whose
// elements name one runs.
const deck = new Map();

// The deck's components, each stated again by its own module: a component the deck no longer
// has is forgotten.
export function deckComponents(tags) {
  for (const tag of [...deck.keys()]) {
    if (!tags.includes(tag)) {
      deck.delete(tag);
      deckGeneration += 1;
    }
  }
}

export function deckComponent(tag, record) {
  if (deck.get(tag) !== record) {
    deckGeneration += 1;
  }
  deck.set(tag, record);
}

// What a design is handed: the call's props without `design` and the optional roles the design
// does not draw, each limited list cut to its limit, and the values designs' values laid under
// what the call states.
function handed(own, design) {
  const out = { ...own };
  delete out.design;
  for (const role of design.hidden) {
    delete out[role];
  }
  for (const [role, limit] of design.limits) {
    if (Array.isArray(out[role])) {
      out[role] = out[role].slice(0, limit);
    }
  }
  for (const [name, value] of design.values) {
    if (out[name] === undefined) {
      out[name] = value;
    }
  }
  return out;
}

// A call that `run` draws inside a frame at the call, so what it draws records the call it was
// built in: the call keeps its tag and props and holds the drawing as its children, which the
// builder stands in its place.
function framed(type, own, key, at, run) {
  const { calls, items } = stack();
  frames.push({ at });
  let drawn;
  try {
    drawn = run();
  } finally {
    frames.pop();
  }
  return {
    $$tc: "element",
    type,
    props: { ...own, children: drawn },
    key: key ?? null,
    source: at ?? null,
    calls,
    items,
  };
}

// A call of a deck design, drawn by its design in a frame at the call. A drawing of one element
// takes the call's key. A design the component does not have draws nothing, and the builder
// reports the call.
function deckCall(type, own, key, at, design) {
  return framed(type, own, key, at, () => {
    if (!design) {
      return null;
    }
    const drawn = design.draw(handed(own, design));
    if (drawn && typeof drawn === "object" && drawn.$$tc === "element") {
      return derived({ ...drawn, key: drawn.key ?? key ?? null }, drawn);
    }
    return drawn;
  });
}

// Whether `name` is a key of `object` itself, not of its prototype (`toString`).
const hasOwn = (object, name) => Object.prototype.hasOwnProperty.call(object, name);

// A call of a library contract's tag (or an alias of one) whose design is a library tree
// design: the design's function runs at once in a frame at the call, handed the props the
// design takes, its values designs' values laid under them and each list cut to the design's
// limit, so an element it builds records the call and `literal_of` reaches the call's prop.
// The call stays an element of its tag, with its props as written and what the function
// drew as its children, so its path names the tag and its design can change in place
// (`docs/design/component-model.md`, 「전개와 평가」). `undefined` for any other call: a
// native design, an unknown one and a design that is no name are the registry's to tell.
function drawn(type, props, key, at) {
  const alias = hasOwn(ALIASES, type) ? ALIASES[type] : undefined;
  const component = alias ? alias[0] : type;
  const entry = hasOwn(DESIGNS, component) ? DESIGNS[component] : undefined;
  if (!entry) {
    return undefined;
  }
  const named = alias ? alias[1] : props.design == null ? entry.default : props.design;
  const design = typeof named === "string" && hasOwn(entry.designs, named) ? entry.designs[named] : undefined;
  if (!design) {
    return undefined;
  }
  const given = { ...design.values };
  for (const name of design.takes) {
    if (props[name] !== undefined) {
      given[name] = props[name];
    }
  }
  for (const name of Object.keys(design.limits)) {
    if (Array.isArray(given[name])) {
      given[name] = given[name].slice(0, design.limits[name]);
    }
  }
  try {
    return framed(type, props, key, at, () => design.draw(given));
  } catch (e) {
    return error("library-invalid", `<${type}> design ${named} threw: ${e}`, at);
  }
}

// A function component run in a frame at its call: what it returns stands where it was called.
function call(type, own, key, at) {
  frames.push({ at });
  let out;
  try {
    out = type(own);
  } finally {
    frames.pop();
  }
  // What a function component returns stands where it was called: it takes the
  // call's key and, when its own elements were built without a position, the call's.
  if (out && typeof out === "object" && out.$$tc === "element") {
    const placed = out.source === null && at !== null;
    // The call it now stands at is no longer a call it was built in, and the callbacks
    // around that call are its own. A position is compared by value: what a kept call
    // returned holds the position as an evaluation before made it.
    const moved = placed && out.calls.length > 0 && keyed(out.calls[0]) === keyed(at);
    return derived(
      {
        ...out,
        key: out.key ?? key ?? null,
        source: out.source ?? at ?? null,
        calls: moved ? out.calls.slice(1) : out.calls,
        items: moved ? out.items.slice(1) : out.items,
      },
      out,
    );
  }
  return out;
}

// `copy`, an element the runtime made as a copy of `from`, marked as made and as holding what
// `from` holds, so a call `from` came from that is made again reaches the copy too.
function derived(copy, from) {
  Object.defineProperty(copy, "$$tcMemo", { value: nextMemo++, enumerable: false, configurable: true });
  Object.defineProperty(copy, "$$tcFrom", { value: from, enumerable: false });
  lowered(copy);
  return copy;
}

// The least mark among the elements `value` holds as children, or `Infinity` for none: an
// element no runtime call made, which carries no mark, gives 0, so whatever holds it is walked.
function lowestIn(value) {
  if (Array.isArray(value)) {
    if (swapping !== null) {
      scanned += value.length;
    }
    let low = Infinity;
    for (const v of value) {
      low = Math.min(low, lowestIn(v));
    }
    return low;
  }
  if (value !== null && typeof value === "object" && (value.$$tc === "element" || value.$$tc === "error")) {
    return value.$$tcLow ?? 0;
  }
  return Infinity;
}

// Marks `out`, an element given its mark, with the least mark among the elements it holds,
// itself and the copy it was made from included: an element made outside that range is none of
// them.
function lowered(out) {
  const children = out.props?.children;
  let low = Math.min(out.$$tcMemo, lowestIn(children));
  if (out.$$tcFrom !== undefined) {
    low = Math.min(low, out.$$tcFrom.$$tcLow ?? 0);
  }
  Object.defineProperty(out, "$$tcLow", { value: low, enumerable: false, configurable: true });
  if (Array.isArray(children) && children.length >= INDEXED && !indexes.has(children)) {
    indexes.set(children, indexed(children));
  }
}

// Whether `v`, an entry of a list of children, is one the host reads as an entry of the list
// itself: an element, a text or a number.
function readAsEntry(v) {
  return typeof v === "object"
    ? v !== null && !Array.isArray(v) && v.$$tc !== "error"
    : typeof v === "string" || typeof v === "number";
}

// The index of `list`, a list of children (`indexes`).
function indexed(list) {
  const n = list.length;
  if (swapping !== null) {
    scanned += n;
  }
  // The least mark the next element after each place may hold, so an element whose range
  // reaches past the next one's is left to `rest` and does not push the elements after it
  // there.
  const after = new Array(n + 1);
  after[n] = Infinity;
  for (let i = n - 1; i >= 0; i--) {
    const v = list[i];
    const low = v !== null && typeof v === "object" && v.$$tc === "element" ? v.$$tcLow : undefined;
    after[i] = low === undefined ? after[i + 1] : low;
  }
  const at = [];
  const low = [];
  const high = [];
  const rest = [];
  let plainList = true;
  let last = -Infinity;
  for (let i = 0; i < n; i++) {
    const v = list[i];
    plainList &&= readAsEntry(v);
    if (Array.isArray(v)) {
      rest.push(i);
    } else if (v !== null && typeof v === "object" && v.$$tc === "element") {
      const memo = v.$$tcMemo;
      const least = v.$$tcLow;
      if (memo !== undefined && least !== undefined && least > last && memo < after[i + 1]) {
        at.push(i);
        low.push(least);
        high.push(memo);
        last = memo;
      } else {
        rest.push(i);
      }
    }
  }
  return { at, low, high, rest, plain: plainList };
}

export function jsxDEV(type, props, key, isStaticChildren, source) {
  let own = props;
  let end;
  if (props && Object.prototype.hasOwnProperty.call(props, END)) {
    ({ [END]: end, ...own } = props);
  }
  const at = located(source, end);
  if (type === Fragment) {
    return own.children ?? null;
  }
  return element(type, own, key, at);
}

// The element of `type` written with `own` and `key` at `at`, inside the calls and callbacks
// running now: the one kept where it was made before, else made.
function element(type, own, key, at, fresh = false) {
  start();
  if (typeof type === "function") {
    type = current(type);
  }
  const k =
    typeof type === "function" || typeof type === "string"
      ? keyed([deckGeneration, own, key ?? null, at, frames])
      : undefined;

  if (k !== undefined && !fresh) {
    const kept = keptIn(keptNow, type, k) ?? keptIn(keptBefore, type, k);
    if (kept !== undefined) {
      keep(type, k, kept);
      return kept;
    }
  }
  made += 1;
  const out = make(type, own, key, at);
  // A call no key reads, or one giving no element (a list, a text), is made again only by
  // running its caller.
  const isElement = out && typeof out === "object" && (out.$$tc === "element" || out.$$tc === "error");
  if (typeof type === "function" && (k === undefined || !isElement)) {
    uncached.add(type);
  }
  if (k !== undefined && out && typeof out === "object" && (out.$$tc === "element" || out.$$tc === "error")) {
    Object.defineProperty(out, "$$tcMemo", { value: nextMemo++, enumerable: false, configurable: true });
    lowered(out);
    if (typeof type === "function") {
      // What the call was made with, so a call of a module run again can be made again here.
      Object.defineProperty(out, "$$tcCall", {
        value: { type, own, key, at, frames: frames.slice(), k },
        enumerable: false,
      });
      note(type, k, out);
    }
    keep(type, k, out);
  }
  return out;
}

// The deck's generation of component records, which an evaluation that changes it reads anew.
globalThis.__tcGeneration = function generation() {
  return deckGeneration;
};

// Whether `value` is an element the runtime made.
function isElement(value) {
  return value !== null && typeof value === "object" && value.$$tc === "element";
}

// The tree `root` with every call of a function `olds` export made again with the function
// `news` exports under the same name, and every element they export put where it stood by the
// element the module now exports, each element holding one copied: the tree the importers of
// the modules run again give, where they use those modules' exports only as element types or,
// for the modules `values` names, as children written directly in an element. `null` where it
// cannot be: an export added, taken out, no longer a function or an element, a value export
// that is neither, or the deck's component records changed since `generation`.
globalThis.__tcRelink = function relink(olds, news, values, root, generation) {
  // The calls made again belong to the tree as it is, not to an evaluation of their own.
  starting = false;
  if (deckGeneration !== generation) {
    return null;
  }
  const swap = new Map();
  // The elements the modules exported, by the element they export now.
  const stand = new Map();
  for (let i = 0; i < olds.length; i++) {
    const before = Object.keys(olds[i]).sort();
    const after = Object.keys(news[i]).sort();
    if (before.join("\u0000") !== after.join("\u0000")) {
      return null;
    }
    for (const name of before) {
      const was = olds[i][name];
      const now = news[i][name];
      if (typeof was === "function") {
        if (typeof now !== "function") {
          return null;
        }
        swap.set(was, now);
      } else if (values[i]) {
        if (isElement(was)) {
          // An element no runtime call made cannot be told from the copies the deck's code made.
          if (!isElement(now) || was.$$tcMemo === undefined) {
            return null;
          }
          if (was !== now) {
            stand.set(was, now);
          }
        } else if (!Object.is(was, now)) {
          return null;
        }
      }
    }
  }
  // An element holds only elements made before it, so one made before the first call of a
  // swapped function, or before an element put in the tree anew, holds none of them.
  // The marks of those elements, in order: an element holds one of them only where the mark lies
  // between the least mark it holds and its own.
  const marks = [];
  for (const was of stand.keys()) {
    marks.push(was.$$tcMemo);
  }
  for (const was of swap.keys()) {
    if (uncached.has(was)) {
      return null;
    }
    for (const out of madeBy.get(was)?.values() ?? []) {
      marks.push(out.$$tcMemo);
    }
  }
  marks.sort((a, b) => a - b);
  const first = marks.length > 0 ? marks[0] : Infinity;
  // Whether the element `value` holds none of the elements marked.
  const holdsNone = (value) => {
    const memo = value.$$tcMemo;
    if (memo === undefined) {
      return false;
    }
    if (memo < first) {
      return true;
    }
    const low = value.$$tcLow;
    if (low === undefined) {
      return false;
    }
    let lo = 0;
    let hi = marks.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (marks[mid] < low) {
        lo = mid + 1;
      } else {
        hi = mid;
      }
    }
    return lo === marks.length || marks[lo] > memo;
  };
  // The places of `index`'s list a relink looks at, in order: the entries of `rest` and the
  // element whose range holds each mark, found by halving; `undefined` for every place, when
  // the marks are so many that halving for each costs more than reading every entry.
  const sought = (index) => {
    const n = index.at.length;
    if (marks.length * Math.log2(n + 2) >= n) {
      return undefined;
    }
    const places = index.rest.slice();
    let from = 0;
    for (const m of marks) {
      let lo = from;
      let hi = n;
      while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (index.high[mid] < m) {
          lo = mid + 1;
        } else {
          hi = mid;
        }
      }
      from = lo;
      if (lo < n && index.low[lo] <= m) {
        places.push(index.at[lo]);
      }
    }
    places.sort((a, b) => a - b);
    return places.filter((p, i) => i === 0 || places[i - 1] !== p);
  };
  // The copy of `value`, an element some of whose children a relink made anew, holding
  // `children` in their place: marked as made and as holding no mark below the least of
  // `value`'s and the new children's, with which of the children the host reads stand anew
  // by their place among them (`$$tcChanges`). A list the host reads entry for entry, each
  // entry put anew an element in place of an element, gives the places it was put at; any
  // other is compared entry for entry.
  const copied = (value, children) => {
    const was = value.props.children;
    const out = { ...value, props: { ...value.props, children } };
    Object.defineProperty(out, "$$tcMemo", { value: nextMemo++, enumerable: false });
    const put = Array.isArray(children) ? putIn.get(children) : [[0, was, children]];
    const direct =
      put !== undefined &&
      put.every(([, w, p]) => isElement(w) && isElement(p)) &&
      (!Array.isArray(was) || (indexes.get(was)?.plain ?? plain(was) !== undefined));
    let changes;
    if (direct) {
      let low = value.$$tcLow ?? 0;
      changes = [];
      for (const [i, w, p] of put) {
        changes.push([i, p]);
        replaced.push(w.$$tcMemo);
        low = Math.min(low, p.$$tcLow ?? 0);
      }
      Object.defineProperty(out, "$$tcLow", { value: low, enumerable: false, configurable: true });
    } else {
      lowered(out);
      const before = plain(was) ?? leaves(was, []);
      const now = plain(children) ?? leaves(children, []);
      if (before.length !== now.length) {
        throw refused;
      }
      changes = [];
      for (let i = 0; i < before.length; i++) {
        scanned += 1;
        if (before[i] !== now[i]) {
          if (typeof before[i] !== "object" || typeof now[i] !== "object") {
            throw refused;
          }
          changes.push([i, now[i]]);
          replaced.push(before[i].$$tcMemo);
        }
      }
    }
    Object.defineProperty(out, "$$tcChanges", { value: changes, enumerable: false });
    replaced.push(value.$$tcMemo);
    return out;
  };
  const done = new Map();
  // The exported elements the tree held, each put anew where it stood.
  const standing = new Set();
  const patch = (value) => {
    if (stand.has(value)) {
      standing.add(value);
      return stand.get(value);
    }
    if (Array.isArray(value)) {
      let index = undefined;
      if (value.length >= INDEXED) {
        index = indexes.get(value);
        if (index === undefined) {
          index = indexed(value);
          indexes.set(value, index);
        }
      }
      const places = index === undefined ? undefined : sought(index);
      let out = value;
      let put = null;
      const look = (i) => {
        scanned += 1;
        const v = value[i];
        // An element made before the first swapped call holds none of them.
        if (v !== null && typeof v === "object" && !Array.isArray(v) && holdsNone(v)) {
          return;
        }
        const p = patch(v);
        if (p !== v) {
          if (out === value) {
            out = value.slice();
            put = [];
          }
          out[i] = p;
          put.push([i, v, p]);
        }
      };
      if (places === undefined) {
        for (let i = 0; i < value.length; i++) {
          look(i);
        }
      } else {
        for (const i of places) {
          look(i);
        }
      }
      if (out !== value) {
        putIn.set(out, put);
        if (index !== undefined) {
          carry(index, out, put);
        }
      }
      return out;
    }
    if (!value || typeof value !== "object" || value.$$tc !== "element" || holdsNone(value)) {
      return value;
    }
    if (done.has(value)) {
      return done.get(value);
    }
    walked += 1;
    // An element no runtime call made (a copy the deck's code made) cannot be made again.
    if (value.$$tcMemo === undefined) {
      throw refused;
    }
    let out = value;
    const call = value.$$tcCall;
    const again = (fresh) => {
      frames.splice(0, frames.length, ...call.frames);
      try {
        return element(call.type, call.own, call.key, call.at, fresh);
      } finally {
        frames.length = 0;
      }
    };
    if (call && swap.has(call.type)) {
      out = again(false);
    } else if (fromSwapped(value)) {
      // A copy of what a swapped call made: its own call is made again, or it cannot be.
      if (!call) {
        throw refused;
      }
      out = again(true);
    } else if (value.props && value.props.children !== undefined) {
      const children = patch(value.props.children);
      if (children !== value.props.children) {
        out = copied(value, children);
        if (call) {
          Object.defineProperty(out, "$$tcCall", { value: call, enumerable: false });
          keep(call.type, call.k, out);
          note(call.type, call.k, out);
        }
      }
    }
    done.set(value, out);
    return out;
  };
  // Whether `value` copies, through the copies it was made from, what a swapped call made.
  const fromSwapped = (value) => {
    for (let v = value.$$tcFrom; v; v = v.$$tcFrom) {
      if (v.$$tcCall && swap.has(v.$$tcCall.type)) {
        return true;
      }
    }
    return false;
  };
  const replaced = [];
  for (const [was, now] of swap) {
    replacedBy.set(was, now);
  }
  swapping = swap;
  try {
    const tree = patch(root);
    // An exported element the tree does not hold is one an earlier change put anew in a copy
    // of the element that placed it: the module that exports it is run through its importer.
    if (standing.size !== stand.size) {
      return null;
    }
    if (tree !== root) {
      Object.defineProperty(tree, "$$tcReplaced", { value: replaced, enumerable: false });
    }
    return tree;
  } catch (e) {
    if (e === refused) {
      return null;
    }
    throw e;
  } finally {
    swapping = null;
  }
};

// Thrown where a tree cannot have its calls made again.
const refused = {};

// Gives `out`, a copy of a long list indexed by `index` with the entries `put` put anew, the
// index of the list it copies, the places put anew among those looked at every time. A copy
// whose entries looked at every time pass a quarter of it keeps no index, and the relink that
// reaches it indexes it again.
function carry(index, out, put) {
  const rest = index.rest.slice();
  for (const [i] of put) {
    if (!rest.includes(i)) {
      rest.push(i);
    }
  }
  if (rest.length > Math.max(INDEXED, out.length >> 2)) {
    return;
  }
  rest.sort((a, b) => a - b);
  indexes.set(out, {
    at: index.at,
    low: index.low,
    high: index.high,
    rest,
    plain: index.plain && put.every(([, , p]) => readAsEntry(p)),
  });
}

// `value` when it is a list the host reads entry for entry: each entry an element, a text or
// a number; `undefined` for any other.
function plain(value) {
  if (!Array.isArray(value)) {
    return undefined;
  }
  if (swapping !== null) {
    scanned += value.length;
  }
  for (let i = 0; i < value.length; i++) {
    const v = value[i];
    if (typeof v === "object" ? v === null || Array.isArray(v) || v.$$tc === "error" : typeof v !== "string" && typeof v !== "number") {
      return undefined;
    }
  }
  return value;
}

// The children `value` holds as the host reads them, in order: texts and elements, with
// nothing for an empty value or an error element.
function leaves(value, out) {
  if (value === undefined || value === null || typeof value === "boolean") {
    return out;
  }
  if (Array.isArray(value)) {
    if (swapping !== null) {
      scanned += value.length;
    }
    for (const v of value) {
      leaves(v, out);
    }
    return out;
  }
  if (typeof value === "object" && value.$$tc === "error") {
    return out;
  }
  out.push(value);
  return out;
}

// The element `type` makes with `own`, written at `at`.
function make(type, own, key, at) {
  if (typeof type === "function") {
    return call(type, own, key, at);
  }
  if (typeof type === "string" && deck.has(type)) {
    const record = deck.get(type);
    const id = typeof own.design === "string" ? own.design : record.default;
    const design = id === null ? undefined : record.designs[id];
    if (design || record.default !== null) {
      return deckCall(type, own, key, at, design);
    }
  }
  if (typeof type === "string") {
    const out = drawn(type, own, key, at);
    if (out !== undefined) {
      return out;
    }
  }
  if (typeof type !== "string" || !REGISTERED.has(type)) {
    const name = typeof type === "string" ? type : String(type);
    return {
      ...error("component-unknown", `<${name}> is not a TypeSlides component`, at),
      component: name,
      key: key ?? null,
    };
  }
  const { calls, items } = stack();
  return {
    $$tc: "element",
    type,
    props: own,
    key: key ?? null,
    source: at ?? null,
    calls,
    items,
  };
}

export function jsx(type, props, key) {
  return jsxDEV(type, props, key, false, undefined);
}

export const jsxs = jsx;
