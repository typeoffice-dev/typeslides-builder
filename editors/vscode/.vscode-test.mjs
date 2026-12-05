// The extension's tests run in a VS Code window opened on a copy of testing/decks/quarterly,
// whose workspace settings point typeslides.path at the typeslides executable named by
// TYPESLIDES_CLI (the repository's debug build when unset).
import { defineConfig } from "@vscode/test-cli";
import { cpSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "../..");
const cli = resolve(process.env.TYPESLIDES_CLI ?? join(repo, "target/debug/typeslides"));

// The copy lives beside the VS Code download, which git ignores, and is replaced on every run.
const workspace = join(here, ".vscode-test", "workspace", "quarterly");
rmSync(workspace, { recursive: true, force: true });
cpSync(join(repo, "testing/decks/quarterly"), workspace, { recursive: true });
mkdirSync(join(workspace, ".vscode"));
writeFileSync(join(workspace, ".vscode/settings.json"), JSON.stringify({ "typeslides.path": cli }, null, 2));

export default defineConfig({
  files: "dist/test/**/*.test.js",
  workspaceFolder: workspace,
  launchArgs: ["--disable-extensions"],
  env: { TYPESLIDES_TEST_CLI: cli },
  mocha: { ui: "tdd", timeout: 120000 },
});
