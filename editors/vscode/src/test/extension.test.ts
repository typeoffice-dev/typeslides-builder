// Runs in the extension host against the deck folder .vscode-test.mjs prepares: the extension
// activates, registers its commands, and answers a layout report, a hover and signature help
// through `typeslides lsp`.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import * as vscode from "vscode";

const EXTENSION = "typeslides.typeslides";

/** Asks `ask` until `done` holds of its answer; the server answers once its first build is done. */
async function until<T>(ask: () => Thenable<T>, done: (answer: T) => boolean): Promise<T> {
  const deadline = Date.now() + 90000;
  for (;;) {
    const answer = await ask();
    if (done(answer)) {
      return answer;
    }
    if (Date.now() > deadline) {
      assert.fail(`no answer held within 90 s: ${JSON.stringify(answer)}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
}

function hoverText(hovers: vscode.Hover[] | undefined): string {
  return (hovers ?? [])
    .flatMap((h) => h.contents)
    .map((c) => (typeof c === "string" ? c : c.value))
    .join("\n");
}

function deckRoot(): string {
  const folder = vscode.workspace.workspaceFolders?.[0];
  assert.ok(folder, "the tests open a deck folder");
  return folder.uri.fsPath;
}

suite("TypeSlides extension", () => {
  suiteSetup(async () => {
    const cli = process.env.TYPESLIDES_TEST_CLI ?? "";
    assert.ok(fs.existsSync(cli), `no typeslides executable at ${cli}; build it or set TYPESLIDES_CLI`);
    const extension = vscode.extensions.getExtension(EXTENSION);
    assert.ok(extension, `${EXTENSION} is installed in the test window`);
    await extension.activate();
  });

  test("registers its commands", async () => {
    const commands = await vscode.commands.getCommands(true);
    for (const name of ["typeslides.render", "typeslides.layoutReport", "typeslides.types"]) {
      assert.ok(commands.includes(name), `${name} is registered`);
    }
  });

  test("shows a slide's layout report from typeslides lsp", async () => {
    const root = deckRoot();
    const cover = await vscode.workspace.openTextDocument(path.join(root, "slides", "cover.tsx"));
    await vscode.window.showTextDocument(cover);
    // The server answers once its first build of the deck is done; until then the request fails.
    const deadline = Date.now() + 90000;
    let failure: unknown;
    for (;;) {
      try {
        await vscode.commands.executeCommand("typeslides.layoutReport", { root, slide: "cover" });
        break;
      } catch (error) {
        failure = error;
        if (Date.now() > deadline) {
          assert.fail(`no layout report within 90 s: ${String(failure)}`);
        }
        await new Promise((done) => setTimeout(done, 500));
      }
    }
    const shown = vscode.window.activeTextEditor?.document;
    assert.strictEqual(shown?.languageId, "json");
    const report = JSON.parse(shown.getText()) as { slides: unknown[] };
    assert.strictEqual(report.slides.length, 1);
  });

  test("names the part an inherited text size came from in the hover", async () => {
    const plan = await vscode.workspace.openTextDocument(path.join(deckRoot(), "slides", "plan.tsx"));
    await vscode.window.showTextDocument(plan);
    const title = plan.positionAt(plan.getText().indexOf("<Title>") + 2);
    const hovers = await until(
      () => vscode.commands.executeCommand<vscode.Hover[]>("vscode.executeHoverProvider", plan.uri, title),
      (h) => hoverText(h).includes("inherited from"),
    );
    assert.match(hoverText(hovers), /size 40 pt inherited from master `corporate`'s title text style/);
  });

  test("lists a props object's fields in signature help", async () => {
    const media = await vscode.workspace.openTextDocument(path.join(deckRoot(), "slides", "media.tsx"));
    const editor = await vscode.window.showTextDocument(media);
    const at = media.positionAt(media.getText().indexOf('geometry="rect"'));
    await editor.edit((e) => e.insert(at, "spPr={{ ln: {  } }} "));
    const inside = media.positionAt(media.getText().indexOf("ln: { ") + "ln: { ".length);
    const help = await until(
      () =>
        vscode.commands.executeCommand<vscode.SignatureHelp>(
          "vscode.executeSignatureHelpProvider",
          media.uri,
          inside,
        ),
      (h) => (h?.signatures.length ?? 0) > 0,
    );
    assert.match(help.signatures[0].label, /w\?: Length/);
    await vscode.commands.executeCommand("workbench.action.revertAndCloseActiveEditor");
  });
});
