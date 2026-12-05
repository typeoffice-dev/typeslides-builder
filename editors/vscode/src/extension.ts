// The TypeSlides extension: starts `typeslides lsp` over standard input and output for the
// TSX and TS files of every deck folder (a folder holding deck.tsx), beside tsserver,
// and adds the commands its code lenses run.

import * as path from "path";
import * as fs from "fs";
import * as vscode from "vscode";
import {
  DidChangeConfigurationNotification,
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
} from "vscode-languageclient/node";

let client: LanguageClient | undefined;

/** The section the extension's settings are read from. */
const SECTION = "typeslides";
/** The section earlier versions read, read for one release where `SECTION` leaves a key unset. */
const EARLIER_SECTION = "slideglance";
/** The earlier keys already reported, so each is reported once a session. */
const reported = new Set<string>();

/** The setting `key`: set under `SECTION`, else set under `EARLIER_SECTION`, else `fallback`. */
function setting<T>(key: string, fallback: T): T {
  const set = (section: string): T | undefined => {
    const seen = vscode.workspace.getConfiguration(section).inspect<T>(key);
    return seen?.workspaceFolderValue ?? seen?.workspaceValue ?? seen?.globalValue;
  };
  const now = set(SECTION);
  if (now !== undefined) {
    return now;
  }
  const earlier = set(EARLIER_SECTION);
  if (earlier === undefined) {
    return fallback;
  }
  if (!reported.has(key)) {
    reported.add(key);
    vscode.window.showWarningMessage(
      `${EARLIER_SECTION}.${key} is read as ${SECTION}.${key} for one release; rename the setting.`,
    );
  }
  return earlier;
}

/** The typeslides executable: the setting, or the one bundled for this platform. */
function sgPath(context: vscode.ExtensionContext): string {
  const configured = setting<string>("path", "");
  if (configured) {
    return configured;
  }
  const exe = process.platform === "win32" ? "typeslides.exe" : "typeslides";
  return context.asAbsolutePath(path.join("bin", `${process.platform}-${process.arch}`, exe));
}

/** What the server reads: the settings its diagnostics and hints depend on. */
function serverSettings() {
  return {
    reportTypeExpressible: setting<boolean>("reportTypeExpressible", false),
    inlayHints: { frames: setting<boolean>("inlayHints.frames", true) },
  };
}

/** The deck folder above a file: the nearest folder holding deck.tsx. */
function deckRoot(file: string): string | undefined {
  let dir = path.dirname(file);
  for (;;) {
    if (fs.existsSync(path.join(dir, "deck.tsx"))) {
      return dir;
    }
    const up = path.dirname(dir);
    if (up === dir) {
      return undefined;
    }
    dir = up;
  }
}

/** The slide the caret is in: the Slide symbol of the document around the caret. */
async function slideAtCaret(): Promise<{ root: string; slide: string } | undefined> {
  const editor = vscode.window.activeTextEditor;
  if (!editor) {
    return undefined;
  }
  const root = deckRoot(editor.document.uri.fsPath);
  const symbols = await vscode.commands.executeCommand<vscode.DocumentSymbol[]>(
    "vscode.executeDocumentSymbolProvider",
    editor.document.uri,
  );
  const caret = editor.selection.active;
  const stack = [...(symbols ?? [])];
  while (stack.length > 0) {
    const s = stack.pop()!;
    const key = /^Slide "(.*)"$/.exec(s.name);
    if (key && s.range.contains(caret) && root) {
      return { root, slide: key[1] };
    }
    stack.push(...s.children);
  }
  return undefined;
}

type SlideArgs = { root: string; slide: string };

async function render(context: vscode.ExtensionContext, args?: SlideArgs) {
  const target = args ?? (await slideAtCaret());
  if (!client || !target) {
    vscode.window.showInformationMessage("Put the caret in a slide to render it.");
    return;
  }
  const drawn = await client.sendRequest<{ format: string; data: string }>("typeslides/render", {
    root: target.root,
    slide: target.slide,
    format: "svg",
  });
  const panel = vscode.window.createWebviewPanel(
    "typeslides.render",
    `Slide ${target.slide}`,
    vscode.ViewColumn.Beside,
    {},
  );
  const svg = Buffer.from(drawn.data, "base64").toString("utf8");
  panel.webview.html = `<!doctype html><html><body style="margin:0;background:#888">${svg}</body></html>`;
  context.subscriptions.push(panel);
}

async function layoutReport(args?: SlideArgs) {
  const target = args ?? (await slideAtCaret());
  if (!client || !target) {
    vscode.window.showInformationMessage("Put the caret in a slide to see its layout report.");
    return;
  }
  const report = await client.sendRequest("typeslides/layoutReport", {
    root: target.root,
    slide: target.slide,
  });
  const doc = await vscode.workspace.openTextDocument({
    language: "json",
    content: JSON.stringify(report, null, 2),
  });
  await vscode.window.showTextDocument(doc, vscode.ViewColumn.Beside);
}

/** Runs `typeslides types <deck>` for the deck of the active file, which writes its declarations. */
async function writeTypes(context: vscode.ExtensionContext) {
  const file = vscode.window.activeTextEditor?.document.uri.fsPath;
  const root = file ? deckRoot(file) : undefined;
  if (!root) {
    vscode.window.showInformationMessage("Open a file of a deck folder first.");
    return;
  }
  const terminal = vscode.window.createTerminal({ name: "typeslides types", cwd: root });
  terminal.sendText(`"${sgPath(context)}" types .`);
  terminal.show();
}

export function activate(context: vscode.ExtensionContext) {
  const fonts = setting<string>("fonts", "");
  const env = { ...process.env, ...(fonts ? { TYPECORE_FONTS: fonts } : {}) };
  // No transport: the client then talks over the process's standard streams without adding the
  // `--stdio` argument it passes for TransportKind.stdio, which `typeslides lsp` refuses.
  const run = { command: sgPath(context), args: ["lsp"], options: { env } };
  const serverOptions: ServerOptions = { run, debug: run };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [
      { scheme: "file", language: "typescriptreact" },
      { scheme: "file", language: "typescript" },
    ],
    initializationOptions: serverSettings(),
    synchronize: {
      fileEvents: vscode.workspace.createFileSystemWatcher("**/*"),
    },
  };
  client = new LanguageClient(SECTION, "TypeSlides", serverOptions, clientOptions);
  // The server reads its settings under SECTION; the extension sends them with the earlier
  // section's keys already read in, so the server never sees the earlier section.
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((change) => {
      if (change.affectsConfiguration(SECTION) || change.affectsConfiguration(EARLIER_SECTION)) {
        void client?.sendNotification(DidChangeConfigurationNotification.type, {
          settings: { [SECTION]: serverSettings() },
        });
      }
    }),
  );
  context.subscriptions.push(
    vscode.commands.registerCommand("typeslides.render", (args?: SlideArgs) => render(context, args)),
    vscode.commands.registerCommand("typeslides.layoutReport", (args?: SlideArgs) => layoutReport(args)),
    vscode.commands.registerCommand("typeslides.types", () => writeTypes(context)),
  );
  void client.start();
}

export function deactivate(): Thenable<void> | undefined {
  return client?.stop();
}
