// What the host reads of a document's tree, laid out as a list so that a long tree is read a part
// at a time (`typecore-script`): three entries for each part, what it is, the element or value it
// reads and a number.

import { isElement, shownOf } from "./jsx-links.js";

// A value among the children of the element entered last.
const VALUE = 0;
// Enters an element, whose children follow one after the other until it is left; the number is the
// place in the list after that, for a host that holds the element as it is.
const ENTER = 1;
// Leaves what was entered last.
const LEAVE = 2;
// Enters the node read before that stands at the number among the children of the one entered last,
// or the root: some of its children changed, each named by one of the next parts.
const WITHIN = 3;
// An element that stands at the number among the children of the node entered last in place of the
// one read before.
const AT = 4;

// The children of an element are entered too where they are at most this many, this deep: the
// elements a long list stands in are, and the elements of the list are read one by one.
const FEW = 64;
const DEEP = 3;

// The whole tree of `root`.
export function wholeTree(root) {
  const out = [];
  enter(out, root, DEEP);
  return out;
}

function enter(out, element, deep) {
  const at = out.length;
  out.push(ENTER, element, 0);
  const children = [];
  flat(shownOf(element).props.children, children);
  const few = deep > 0 && children.length <= FEW;
  for (const child of children) {
    if (few && isElement(child)) {
      enter(out, child, deep - 1);
    } else {
      out.push(VALUE, child, 0);
    }
  }
  out.push(LEAVE, element, 0);
  out[at + 2] = out.length;
}

function flat(value, out) {
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) {
      flat(value[i], out);
    }
  } else if (value !== undefined) {
    out.push(value);
  }
}

// What changed of the tree of `root`: `changes`, `[at, element, its own list]` each, no list for an
// element that is another one (`./jsx-relink.js`).
export function changesIn(root, changes) {
  const out = [];
  within(out, root, 0, changes);
  return out;
}

function within(out, element, at, changes) {
  out.push(WITHIN, element, at);
  for (const [place, child, own] of changes) {
    if (own === undefined) {
      out.push(AT, child, place);
    } else {
      within(out, child, place, own);
    }
  }
  out.push(LEAVE, element, 0);
}
