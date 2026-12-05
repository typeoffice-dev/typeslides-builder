// Usage: TYPESLIDES_WASM_PKG=<pkg-dir> TYPECORE_FONTS=<fetched fonts> node --test tests/wasm-fonts.mjs
// The wasm build's app font set at startup: a $TYPECORE_FONTS folder that is missing or
// empty stops run-wasm.mjs with exit 2 and the first file that did not read, before it reads the
// deck list or writes the hashes; a fetched folder is not refused.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

const here = dirname(fileURLToPath(import.meta.url));
const runner = resolve(here, "../run-wasm.mjs");
const pkg = resolve(process.env.TYPESLIDES_WASM_PKG ?? resolve(here, "../target/wasm-pkg"));

// run-wasm.mjs over an empty deck list with $TYPECORE_FONTS naming `fonts`.
function run(fonts) {
  const work = mkdtempSync(join(tmpdir(), "typeslides-wasm-fonts-"));
  const list = join(work, "decks.txt");
  const out = join(work, "hashes.json");
  writeFileSync(list, "");
  const env = { ...process.env, TYPECORE_FONTS: fonts };
  const result = spawnSync(process.execPath, [runner, pkg, list, out], { env, encoding: "utf8" });
  const written = existsSync(out);
  rmSync(work, { recursive: true, force: true });
  return { ...result, written };
}

function assertStopsAtStartup(fonts) {
  const result = run(fonts);
  assert.equal(result.status, 2, result.stderr);
  assert.match(
    result.stderr,
    /^\$TYPECORE_FONTS: the app font set reads no face: app font LiberationSans-Regular\.ttf could not be read: .*LiberationSans-Regular\.ttf/,
  );
  assert.equal(result.stderr.trim().split("\n").length, 1, result.stderr);
  assert.equal(result.written, false, "no hashes are written");
}

test("a missing font folder stops the wasm run at startup", () => {
  assertStopsAtStartup(join(tmpdir(), "typeslides-wasm-fonts-no-such-folder"));
});

test("an empty font folder stops the wasm run at startup", () => {
  const empty = mkdtempSync(join(tmpdir(), "typeslides-wasm-fonts-empty-"));
  try {
    assertStopsAtStartup(empty);
  } finally {
    rmSync(empty, { recursive: true, force: true });
  }
});

// A set that reads is not refused: an empty list writes an empty answer.
test("a fetched font folder is not refused", () => {
  const fetched = process.env.TYPECORE_FONTS;
  assert.ok(fetched, "TYPECORE_FONTS names the fetched app fonts");
  const result = run(fetched);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.written, true);
});
