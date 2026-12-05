// The data files a deck reads (`docs/design/deck-inputs.md`, 「참조 API」). `data(path,
// options)` names a file of the deck folder, and every read of it is answered by the host
// the build gives the evaluation, which holds the files as they are for this evaluation. A
// handle holds only what the deck wrote, so a module instance an edit kept reads the file
// as it is now.

function ask(request) {
  const host = globalThis.__tcHost;
  if (typeof host !== "function") {
    throw new Error("data(): this evaluation reads no data files");
  }
  const answer = JSON.parse(host(JSON.stringify(request)));
  if (answer.error !== undefined) {
    throw new Error(answer.error);
  }
  return answer.value;
}

function option(options, name) {
  return options && options[name] !== undefined ? options[name] : null;
}

// One row of `rows()`: its key, and its cells read by column name.
class Row {
  #file;
  #range;
  #index;
  constructor(file, range, index, key) {
    this.#file = file;
    this.#range = range;
    this.#index = index;
    this.key = key;
    Object.freeze(this);
  }

  text(column, options) {
    return ask({
      op: "text",
      ...this.#file,
      range: this.#range,
      index: this.#index,
      column,
      format: option(options, "format"),
    });
  }

  value(column) {
    return ask({
      op: "value",
      ...this.#file,
      range: this.#range,
      index: this.#index,
      column,
    });
  }
}

// A data file of the deck, as `data()` names it.
class DataFile {
  #file;
  constructor(path, options) {
    if (typeof path !== "string") {
      throw new TypeError("data() takes the file's path in the deck folder as a string");
    }
    this.#file = { path, encoding: option(options, "encoding") };
    Object.freeze(this);
  }

  cell(reference, options) {
    return ask({
      op: "cell",
      ...this.#file,
      reference,
      format: option(options, "format"),
      divide: option(options, "divide"),
    });
  }

  table(range, options) {
    return ask({ op: "table", ...this.#file, range, header: option(options, "header") ?? "row" });
  }

  rows(range, options) {
    const keys = ask({ op: "rows", ...this.#file, range, key: option(options, "key") });
    const out = [];
    for (let i = 0; i < keys.length; i++) {
      out.push(new Row(this.#file, range, i, keys[i]));
    }
    return out;
  }
}

export function data(path, options) {
  return new DataFile(path, options);
}
