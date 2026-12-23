// What runs around an element while it is made: `calls`, the positions of the calls it is made
// in, innermost first; `items`, the item indexes of the `map` callbacks, innermost first,
// grouped by site, the element's own and then each call's; `callbacks`, the frames inside it by
// the index of the item a callback runs for. The elements made in one frame share its lists, and
// a call that runs again runs in the frames it ran in.
const outermost = { calls: [], items: [[]], callbacks: [] };
export let frame = outermost;

// Has `inner` run around what is made from now on; answers the frame that ran until then.
export function enterFrame(inner) {
  const outer = frame;
  frame = inner;
  return outer;
}

// The frame inside a call at `at` made in the frame running now; a call without a position stands
// where the one around it does.
export function callFrame(at) {
  const { calls, items } = frame;
  return at === null
    ? { calls, items, callbacks: [] }
    : { calls: [at, ...calls], items: [[], ...items], callbacks: [] };
}

function itemFrame(outer, index) {
  return (outer.callbacks[index] ??= {
    calls: outer.calls,
    items: [[index, ...outer.items[0]], ...outer.items.slice(1)],
    callbacks: [],
  });
}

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
      const outer = frame;
      frame = itemFrame(outer, index);
      try {
        return callback.call(thisArg, value, index, array);
      } finally {
        frame = outer;
      }
    });
  },
  writable: true,
  enumerable: false,
  configurable: true,
});
