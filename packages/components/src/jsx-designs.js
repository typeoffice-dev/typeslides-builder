// The designs that draw a component's calls: the library's tree designs and the document's own.

import { REGISTERED } from "./registered.js";

// Whether `name` is a key of `object` itself, not of its prototype (`toString`).
const hasOwn = (object, name) => Object.prototype.hasOwnProperty.call(object, name);

// The library's names and tree designs (`packages/library/src/designs.js`).
let ALIASES = {};
let DESIGNS = {};

export function library(aliases, designs) {
  ALIASES = aliases;
  DESIGNS = designs;
}

// The document's generation of components: what was made under an earlier one is not taken.
export let generation = 0;

// The document's own components and its designs of library components, by tag
// (`docs/design/component-model.md`, library components and document components): each
// `{ default, designs }`, the default design `null` for a library contract's, and each design
// `{ draw, values, hidden, limits }`. The host's modules state them before a module whose
// elements name one runs.
const deck = new Map();

// The document's components, each stated again by its own module: a component the document no
// longer has is forgotten.
export function deckComponents(tags) {
  for (const tag of [...deck.keys()]) {
    if (!tags.includes(tag)) {
      deck.delete(tag);
      generation += 1;
    }
  }
}

export function deckComponent(tag, record) {
  if (deck.get(tag) !== record) {
    generation += 1;
  }
  deck.set(tag, record);
}

// What a design of the document is handed: the call's props without `design` and the optional
// roles the design does not draw, each limited list cut to its limit, and the values designs'
// values laid under what the call states.
export function handed(own, design) {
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

// What a tree design of the library is handed: the props it takes, its values designs' values
// laid under them and each list cut to the design's limit.
export function taking(own, design) {
  const given = { ...design.values };
  for (const name of design.takes) {
    if (own[name] !== undefined) {
      given[name] = own[name];
    }
  }
  for (const name of Object.keys(design.limits)) {
    if (Array.isArray(given[name])) {
      given[name] = given[name].slice(0, design.limits[name]);
    }
  }
  return given;
}

// The design that draws a call of `type`, a component's name, written with `own`: one of the
// document's (`ofDocument`, without a `design` where the component has none of that name, which
// draws nothing and the builder reports) or a tree design of the library's. `null` for any other
// call: a native design, an unknown one and a design that is no name are the registry's to tell.
export function designOf(type, own) {
  const record = deck.get(type);
  if (record !== undefined) {
    const id = typeof own.design === "string" ? own.design : record.default;
    const design = id !== null && hasOwn(record.designs, id) ? record.designs[id] : null;
    if (design !== null || record.default !== null) {
      return { ofDocument: true, name: id, design };
    }
  }
  const alias = hasOwn(ALIASES, type) ? ALIASES[type] : undefined;
  const component = alias ? alias[0] : type;
  const entry = hasOwn(DESIGNS, component) ? DESIGNS[component] : undefined;
  if (!entry) {
    return null;
  }
  const name = alias ? alias[1] : own.design == null ? entry.default : own.design;
  const design = typeof name === "string" && hasOwn(entry.designs, name) ? entry.designs[name] : null;
  return design ? { ofDocument: false, name, design } : null;
}

// The components the registry takes as they are written unless the document draws them.
const written = new Map();

// Whether a call of `type` stands as it is written, with no design to run.
export function takenAsWritten(type) {
  let yes = written.get(type);
  if (yes === undefined) {
    yes = REGISTERED.has(type) && !hasOwn(ALIASES, type) && !hasOwn(DESIGNS, type);
    written.set(type, yes);
  }
  return yes && !deck.has(type);
}
