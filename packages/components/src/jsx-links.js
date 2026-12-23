// Which elements hold which. An element that can be made anew where it stands has a node, which
// names what holds it, so a change reaches what holds the element without a look through any list
// of children (`docs/design/architecture.md`, 「빠른 경로」): a call of a component, an element
// holding one, and an element a module made that another run holds.

const define = Object.defineProperty;
// Taken before any module of the document runs, which finds neither: when an object goes is
// nothing a document may read.
const Weak = globalThis.WeakRef;
delete globalThis.WeakRef;
delete globalThis.FinalizationRegistry;

// Where a link leads beside a place among the children the host reads: to the call that returned
// the element or the copy made of it, to a call that read what it is while it ran, and to the call
// that was running when it was made. No link leads to a call given an element: what it gives
// depends on what it read of it alone.
export const FROM = -1;
export const READ = -2;
export const MADE = -3;

// The links of an element many hold are looked through for those leading nowhere each time the
// list has doubled, never below this length.
const ROOM = 16;

const memo = { value: 0, enumerable: false, configurable: false, writable: false };
const hidden = { value: null, enumerable: false, configurable: false, writable: true };

// The mark the next element takes. A mark is odd for an element a module made outside every call.
let nextMark = 2;

// The mark a run starting now gives its first element: whatever has a lower one was made before.
export function markNow() {
  return nextMark;
}

export function isElement(value) {
  return value !== null && typeof value === "object" && value.$$tc === "element";
}

// `element`, made by the runtime, marked with the number the host takes its reading of again by;
// `outside` says it was made outside every call. A copy the document's code makes has no mark.
export function marked(element, outside) {
  memo.value = outside ? nextMark + 1 : nextMark;
  nextMark += 2;
  define(element, "$$tcMemo", memo);
  return element;
}

// The node of `entry`, an element or the record of a call that gave none:
// - `ref`: a weak reference to the entry, once something names it;
// - `turn`: how often what the entry holds was replaced; a link made before leads nowhere;
// - `holders`: the links to what holds the entry, one or many;
// - `made`: the token of the run it was last made or taken in (`./jsx-elements.js`), `null` where
//   it is not known;
// - `call`: the call it stands for, or the copy it is;
// - `shown`: what the element is now, `{ type, props, key }`, once it is read through the runtime.
export function nodeOf(entry) {
  const was = entry.$$tcNode;
  if (was !== undefined) {
    return was;
  }
  const node = { ref: null, turn: 0, holders: null, made: null, call: null, shown: null };
  hidden.value = node;
  define(entry, "$$tcNode", hidden);
  return node;
}

// `element`'s type, props and key, read by the runtime itself.
export function shownOf(element) {
  return element.$$tcNode?.shown ?? element;
}

export function refOf(entry) {
  const node = nodeOf(entry);
  return (node.ref ??= new Weak(entry));
}

// Links `child` to `holder`, which holds it at `at`.
export function link(child, holder, at) {
  const node = nodeOf(child);
  const to = { ref: refOf(holder), turn: holder.$$tcNode.turn, at };
  const { holders } = node;
  if (holders === null) {
    node.holders = to;
  } else if (holders.links === undefined) {
    node.holders = stands(holders) ? { links: [holders, to], room: ROOM } : to;
  } else {
    if (holders.links.length >= holders.room) {
      holders.links = holders.links.filter(stands);
      holders.room = Math.max(ROOM, holders.links.length * 2);
    }
    holders.links.push(to);
  }
}

// Whether `link` leads to an entry that still holds what it held then.
function stands(link) {
  const holder = link.ref.deref();
  return holder !== undefined && holder.$$tcNode.turn === link.turn;
}

// The links of `node`'s element to what holds it now.
export function holdersOf(node) {
  const { holders } = node;
  if (holders === null) {
    return [];
  }
  return holders.links === undefined ? (stands(holders) ? [holders] : []) : holders.links.filter(stands);
}

// Whether `child` can be made anew where it stands: it has a node, or a module made it, whose
// next run may put another in its place. What the module running now made is made again with it,
// so a run of a module says the mark it started at (`since`), and a call's run none. A copy the
// document's code made of an element is neither: what made it read the element, and makes it again.
export function changes(child, since) {
  return child.$$tcNode !== undefined || (child.$$tcMemo % 2 === 1 && child.$$tcMemo < since);
}

// The children counted so far as the host counts them: elements, texts and numbers, the lists
// among them read in place, with nothing for an empty value or an error element.
let counted = 0;

// Links the elements among `children` that can be made anew to `holder`, each at its place.
export function hold(holder, children, since) {
  counted = 0;
  held(holder, children, since);
}

function held(holder, value, since) {
  if (typeof value !== "object") {
    if (typeof value === "string" || typeof value === "number") {
      counted += 1;
    }
  } else if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) {
      held(holder, value[i], since);
    }
  } else if (value !== null && value.$$tc !== "error") {
    if (changes(value, since)) {
      link(value, holder, counted);
    }
    counted += 1;
  }
}

// Links `from` to `entry`, which stands as `from` does.
export function follow(entry, from, since) {
  if (changes(from, since)) {
    link(from, entry, FROM);
  }
}
