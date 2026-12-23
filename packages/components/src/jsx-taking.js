// Taking what a run made before: an entry it makes alike, of the same type, props and key at the
// same position in the same frame, is the one it made when it last ran.

import { frame } from "./jsx-frames.js";
import { shownOf } from "./jsx-links.js";
import { same } from "./jsx-values.js";

// The function each function a module exported was replaced by when the module ran again alone. A
// module not run since still calls the one it imported, which stands for the one exported now.
const replacedBy = new WeakMap();

export function standFor(was, now) {
  replacedBy.set(was, now);
}

// The function `type` stands for now: itself, or the last of the functions that replaced it.
export function current(type) {
  let now = replacedBy.get(type);
  if (now === undefined) {
    return type;
  }
  for (let next = replacedBy.get(now); next !== undefined; next = replacedBy.get(now)) {
    now = next;
  }
  replacedBy.set(type, now);
  return now;
}

// Asked, while calls are made again, whether an entry can be taken, once what it holds is as it
// is now (`./jsx-relink.js`).
export let refresh = null;

export function refreshing(ask) {
  refresh = ask;
}

// The most entries of one position looked through for the one made alike.
const NEAR = 8;
// No place in a run's `was`.
export const NOTHING = -1;
// The place in the run's `was` of the first call that stands where the entry looked for last does
// and is not made alike.
export let stood = NOTHING;

// The place in `here.was` of the entry made of `type` with `own` and `key` at `at` in the frame
// running now, or `NOTHING`.
export function sought(here, type, own, key, at) {
  const { was, next } = here;
  stood = NOTHING;
  if (next < was.length && was[next] !== null && alike(was, next, type, own, key, at)) {
    return next;
  }
  here.places ??= byPosition(was);
  const places = here.places.get(at);
  if (places === undefined) {
    return NOTHING;
  }
  const { list } = places;
  while (places.from < list.length && (list[places.from] < next || was[list[places.from]] === null)) {
    places.from += 1;
  }
  const end = Math.min(list.length, places.from + NEAR);
  for (let i = places.from; i < end; i++) {
    const place = list[i];
    if (place !== next && was[place] !== null && alike(was, place, type, own, key, at)) {
      return place;
    }
  }
  return NOTHING;
}

function byPosition(was) {
  const out = new Map();
  for (let i = 0; i < was.length; i++) {
    const entry = was[i];
    if (entry === null) {
      continue;
    }
    const call = entry.$$tcNode?.call ?? null;
    const at = call === null ? entry.source : call.at;
    const places = out.get(at);
    if (places === undefined) {
      out.set(at, { list: [i], from: 0 });
    } else {
      places.list.push(i);
    }
  }
  return out;
}

function alike(was, place, type, own, key, at) {
  const entry = was[place];
  const call = entry.$$tcNode?.call ?? null;
  if (call === null) {
    const shown = shownOf(entry);
    return (
      entry.source === at &&
      shown.type === type &&
      entry.items === frame.items &&
      entry.calls === frame.calls &&
      shown.key === key &&
      same(own, shown.props) &&
      (refresh === null || refresh(entry))
    );
  }
  if (call.at !== at || call.frame !== frame) {
    return false;
  }
  if (
    call.kept &&
    current(call.type) === type &&
    call.key === key &&
    same(own, call.own) &&
    (refresh === null || refresh(entry))
  ) {
    return true;
  }
  if (stood === NOTHING) {
    stood = place;
  }
  return false;
}
