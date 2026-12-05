// Usage: node run-wasm.mjs <pkg-dir> <deck-list.txt> <out.json>
// Hashes every listed deck through the wasm-pack (nodejs target) build in <pkg-dir>, its
// text drawn in the app font set in $TYPECORE_FONTS when that is set. A set that reads no
// face stops the run with exit 2 and the first file that did not read, before any deck.
import { createRequire } from "node:module";
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const [pkg, list, out] = process.argv.slice(2);
const require = createRequire(import.meta.url);
// The engine's C side imports one clock, `env.__rquickjs_host_now_us`. A deck cannot
// read it (the context has no Date and Math.random throws), and the host gives a fixed
// time so nothing else can either. The app font set's files are read on demand from
// $TYPECORE_FONTS, the directory the native run reads.
const fonts = process.env.TYPECORE_FONTS ? resolve(process.env.TYPECORE_FONTS) : null;
mkdirSync(resolve(pkg, "node_modules/env"), { recursive: true });
writeFileSync(
  resolve(pkg, "node_modules/env/index.js"),
  `const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const fonts = ${JSON.stringify(fonts)};
module.exports = {
  __rquickjs_host_now_us: () => 0,
  typeslides_has_fonts: () => fonts !== null,
  typeslides_read_font: (file) => {
    if (fonts === null) return undefined;
    try { return new Uint8Array(readFileSync(join(fonts, file))); } catch { return undefined; }
  },
};
`,
);
const wasm = require(resolve(pkg, "typeslides_consistency_wasm.js"));
// A set that reads no face stops the run before any deck is read, as the native run does.
try {
  wasm.check_fonts();
} catch (error) {
  console.error(error.message);
  process.exit(2);
}
const decks = readFileSync(list, "utf8").split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
// A deck folder's files as typeslides_doc::read_folder reads them: every file by
// deck-relative path, base64-encoded, skipping node_modules and hidden entries but for the
// ones the build names (the deck config, the plan file, the glossary).
const kept = JSON.parse(wasm.kept_hidden_files_json());
function sources(root) {
  const out = {};
  for (const file of kept) {
    const path = join(root, file);
    if (existsSync(path) && statSync(path).isFile()) out[file] = readFileSync(path).toString("base64");
  }
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      if (name.startsWith(".") || name === "node_modules") continue;
      const path = join(dir, name);
      if (statSync(path).isDirectory()) {
        walk(path);
      } else {
        out[path.slice(root.length + 1).replaceAll("\\", "/")] = readFileSync(path).toString("base64");
      }
    }
  };
  walk(root);
  return out;
}
const entries = decks.map((path) => {
  const key = JSON.stringify(path.replaceAll("\\", "/"));
  const hashes = statSync(path).isDirectory()
    ? wasm.source_hashes_json(JSON.stringify(sources(path)))
    : wasm.hashes_json(readFileSync(path));
  return `${key}: ${hashes}`;
});
writeFileSync(out, `{\n${entries.join(",\n")}\n}\n`);
console.log(`${entries.length} deck(s) hashed into ${out}`);
