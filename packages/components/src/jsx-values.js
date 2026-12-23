// The values elements are given: whether two are the same, and which a call can be given again.

// Whether two values given to an element are the same: an element is only itself.
export function same(a, b) {
  if (a === b) {
    return a !== 0 || 1 / a === 1 / b;
  }
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) {
    return a !== a && b !== b;
  }
  if (Array.isArray(a)) {
    if (!Array.isArray(b) || a.length !== b.length) {
      return false;
    }
    for (let i = 0; i < a.length; i++) {
      if (!same(a[i], b[i])) {
        return false;
      }
    }
    return true;
  }
  if (a.$$tc !== undefined || !plain(a) || !plain(b)) {
    return false;
  }
  const names = Object.keys(a);
  const others = Object.keys(b);
  if (names.length !== others.length) {
    return false;
  }
  for (let i = 0; i < names.length; i++) {
    const name = names[i];
    if (name !== others[i] || !same(a[name], b[name])) {
      return false;
    }
  }
  return true;
}

export function plain(value) {
  const proto = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
}

// Whether a call given `value` can be made again where its caller does not run: not one given a
// function, which reads its caller's bindings as they were left, or an object of a class.
export function repeatable(value) {
  switch (typeof value) {
    case "function":
    case "symbol":
    case "bigint":
      return false;
    case "object":
      if (value === null || value.$$tcMemo !== undefined) {
        return true;
      }
      if (Array.isArray(value)) {
        for (let i = 0; i < value.length; i++) {
          if (!repeatable(value[i])) {
            return false;
          }
        }
        return true;
      }
      if (!plain(value)) {
        return false;
      }
      for (const name in value) {
        if (!repeatable(value[name])) {
          return false;
        }
      }
      return true;
    default:
      return true;
  }
}
