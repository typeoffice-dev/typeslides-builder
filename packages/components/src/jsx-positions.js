// Where the elements of a document are written. A position is a number: the place of its entry in
// the table the host keeps beside the tree. A range written in a module keeps its number for as
// long as it stays where it is, so two positions are compared by their numbers alone.

// A line and a column make one number, a column lying below this.
const WIDE = 2 ** 21;

// The start and the end of each position.
const starts = [];
const ends = [];
// The modules that stated positions, by name: each its place in the host's list of files, and the
// positions it stated last, in the order written.
const files = new Map();
// The positions given as objects, by the range they name.
const strangers = new Map();
// What the host has not taken yet: the names of the files, and five numbers for each position, the
// place of its file, the line and column it starts at and those it ends at.
let newFiles = [];
let newPositions = [];

function fileOf(name) {
  let file = files.get(name);
  if (file === undefined) {
    file = { place: files.size, last: [] };
    files.set(name, file);
    newFiles.push(name);
  }
  return file;
}

function position(file, line, column, endLine, endColumn) {
  const at = starts.length;
  starts.push(line * WIDE + column);
  ends.push(endLine * WIDE + endColumn);
  newPositions.push(file.place, line, column, endLine, endColumn);
  return at;
}

// The positions of the elements written in the module `name`, in order: `numbers` states the line
// and column each starts at and those it ends at.
export function stated(name, numbers) {
  const file = fileOf(name);
  const was = file.last;
  const now = [];
  // The positions of `was` by where they start, once an element is not the one written next.
  let byStart = null;
  for (let i = 0; i < numbers.length; i += 4) {
    const start = numbers[i] * WIDE + numbers[i + 1];
    const end = numbers[i + 2] * WIDE + numbers[i + 3];
    let at = was[now.length];
    if (at === undefined || starts[at] !== start) {
      if (byStart === null) {
        byStart = new Map();
        for (const p of was) {
          byStart.set(starts[p], p);
        }
      }
      at = byStart.get(start);
    }
    if (at === undefined || ends[at] !== end) {
      at = position(file, numbers[i], numbers[i + 1], numbers[i + 2], numbers[i + 3]);
    }
    now.push(at);
  }
  file.last = now;
  return now;
}

// The position `source` names, `{ fileName, lineNumber, columnNumber }` with the end when it is
// known: the form other compilers of JSX hand each element's position in.
export function named(source) {
  const { fileName, lineNumber, columnNumber } = source;
  const endLine = source.endLineNumber ?? lineNumber;
  const endColumn = source.endColumnNumber ?? columnNumber;
  const range = `${lineNumber}:${columnNumber}:${endLine}:${endColumn}:${fileName}`;
  let at = strangers.get(range);
  if (at === undefined) {
    at = position(fileOf(fileName), lineNumber, columnNumber, endLine, endColumn);
    strangers.set(range, at);
  }
  return at;
}

// The files and the positions made since the host asked last.
export function newlyStated() {
  const out = [newFiles, newPositions];
  newFiles = [];
  newPositions = [];
  return out;
}
