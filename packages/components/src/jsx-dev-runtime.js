// The JSX runtime decks compile against: `jsxDEV` makes an element (`./jsx-elements.js`), and
// `positionsOf` states where the elements of a module are written (`./jsx-positions.js`). The
// host evaluates a document through `__tcRuntime`.

import { deckComponent, deckComponents, library } from "./jsx-designs.js";
import { documentOf, elementsMade, entryOf } from "./jsx-elements.js";
import { named, newlyStated } from "./jsx-positions.js";
import { changesIn, wholeTree } from "./jsx-reading.js";
import {
  changesOf,
  entriesWalked,
  linksScanned,
  ranAgain,
  relink,
  start,
  step,
  unfinished,
} from "./jsx-relink.js";
import { endRuns, positionsOf, takeReplaced } from "./jsx-runs.js";
import { ALIASES, DESIGNS } from "@typeslides/library/designs.js";

library(ALIASES, DESIGNS);

export { deckComponent, deckComponents, positionsOf };

export const Fragment = Symbol.for("typeslides.fragment");

// The element of `type` written with `props` and `key` at `source`: a position its module stated,
// or `{ fileName, lineNumber, columnNumber }` as other compilers of JSX name one.
export function jsxDEV(type, props, key, isStaticChildren, source) {
  if (type === Fragment) {
    return props.children ?? null;
  }
  const at = typeof source === "number" ? source : source ? named(source) : null;
  return entryOf(type, props, key ?? null, at);
}

export function jsx(type, props, key) {
  return jsxDEV(type, props, key, false, undefined);
}

export const jsxs = jsx;

// What each instance of a module that ran exports, by the specifier it was loaded under.
const instances = new Map();
// The document evaluated last, and what the host reads of it now.
let root = null;
let parts = [];

// What the host evaluates a document through (`typecore-script`). An evaluation begins with
// `start`. The host runs modules and tells of each (`ran`), then either asks for the document the
// entry module exports, once every module an edit reaches ran; or names the changed modules, which
// ran alone (`ranAgain`), and has the document brought to what they export (`relink`, then `step`
// until it is done). Where that leaves modules to run (`unfinished`), an evaluation running them
// follows. The evaluation ends as its tree is laid out for the host to read (`reading`).
globalThis.__tcRuntime = {
  start,
  ran(specifier, namespace) {
    instances.set(specifier, namespace);
  },
  knows: (specifier) => instances.has(specifier),
  document(specifier) {
    root = documentOf(instances.get(specifier).default);
    return root;
  },
  // The module `name` ran again as the instance `now` in place of `was`; `held` names the instances
  // whose exports a module importing it places.
  ranAgain(name, was, now, held) {
    ranAgain(
      name,
      instances.get(was),
      instances.get(now),
      held.map((specifier) => instances.get(specifier)),
    );
  },
  relink: () => relink(root),
  step,
  unfinished() {
    endRuns();
    return unfinished();
  },
  // Lays out what the host reads next (`./jsx-reading.js`): what the last relink changed, where
  // the host reads changes alone (`changed`) and the root is still the element it was, or the whole
  // tree. Answers whether it is the changes.
  reading(changed) {
    endRuns();
    const changes = changesOf(root);
    const alone = changed && changes !== null;
    parts = alone ? changesIn(root, changes) : wholeTree(root);
    return alone;
  },
  parts: () => parts,
  read() {
    parts = [];
  },
  // The names of the files stated since the host asked last and, five numbers each, the positions.
  positions: newlyStated,
  // The marks of the elements that are no longer what the host read of them.
  replaced: takeReplaced,
  // The work so far: elements made, entries looked at to make calls again, and links followed.
  work: () => [elementsMade(), entriesWalked(), linksScanned()],
};
