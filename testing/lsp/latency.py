"""Measures the language server's answers against the latency budget of
docs/design/agent-authoring.md (language server, latency budget), driving `typeslides lsp`
over standard input and output on a copy of a deck folder.

    python3 -I testing/lsp/latency.py <typeslides> <deck-folder> <file> [--rounds N]

A: completion at a child position of <file> and typeslides/allowedChildren, timed from
   the request to its answer. B: completion of a deck value (a slide's layout id).
C: an edit of <file> to the build's diagnostics, timed from the didChange to the
   typeslides/built of that edit, which the server sends right after publishing them;
   also reported apart for the edits that leave the deck building and those that do not.
The deck is copied into a temporary folder, so nothing under it is written. Every figure
names the binary, the deck and $TYPECORE_FONTS it ran with.
"""

import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
from pathlib import Path
from queue import Empty, Queue

HANG = 300.0


class Server:
    def __init__(self, cli, env):
        self.proc = subprocess.Popen(
            [cli, "lsp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env
        )
        self.queue = Queue()
        self.next = 0
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        out = self.proc.stdout
        while True:
            header = b""
            while not header.endswith(b"\r\n\r\n"):
                ch = out.read(1)
                if not ch:
                    return
                header += ch
            length = int(
                [l for l in header.decode().split("\r\n") if l.lower().startswith("content-length")][0]
                .split(":")[1]
            )
            self.queue.put((time.perf_counter(), json.loads(out.read(length))))

    def send(self, message):
        body = json.dumps(message).encode()
        self.proc.stdin.write(b"Content-Length: %d\r\n\r\n" % len(body) + body)
        self.proc.stdin.flush()

    def notify(self, method, params):
        self.send({"jsonrpc": "2.0", "method": method, "params": params})

    def request(self, method, params):
        self.next += 1
        rid = self.next
        start = time.perf_counter()
        self.send({"jsonrpc": "2.0", "id": rid, "method": method, "params": params})
        while True:
            at, msg = self.wait()
            if msg.get("id") == rid and "method" not in msg:
                if "error" in msg:
                    raise RuntimeError(f"{method}: {msg['error']}")
                return msg.get("result"), at - start

    def wait(self):
        try:
            return self.queue.get(timeout=HANG)
        except Empty:
            sys.exit(f"typeslides lsp sent nothing for {HANG} s")

    def until(self, pred):
        while True:
            at, msg = self.wait()
            if pred(msg):
                return at, msg


def uri(path):
    return "file://" + urllib.parse.quote(str(path))


def position(text, offset):
    before = text[:offset]
    line = before.count("\n")
    start = before.rfind("\n") + 1
    return {"line": line, "character": len(before[start:].encode("utf-16-le")) // 2}


def pct(values, p):
    values = sorted(values)
    k = max(0, min(len(values) - 1, round(p / 100 * (len(values) - 1))))
    return values[k]


def report(name, values):
    ms = [v * 1000 for v in values]
    print(
        f"{name}: n {len(ms)} p50 {pct(ms, 50):.1f} ms p95 {pct(ms, 95):.1f} ms "
        f"max {max(ms):.1f} ms"
    )


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cli")
    ap.add_argument("deck")
    ap.add_argument("file")
    ap.add_argument("--rounds", type=int, default=40)
    args = ap.parse_args()
    cli = str(Path(args.cli).resolve())
    print(f"typeslides {cli} ({os.path.getsize(cli)} bytes, modified {time.ctime(os.path.getmtime(cli))})")
    print(f"deck {args.deck} file {args.file} fonts {os.environ.get('TYPECORE_FONTS', '(estimate)')}")
    print(f"load {os.getloadavg()}")
    with tempfile.TemporaryDirectory(prefix="typeslides-lsp-latency-") as tmp:
        root = Path(tmp) / "deck"
        shutil.copytree(args.deck, root)
        path = root / args.file
        text = path.read_text()
        server = Server(cli, dict(os.environ))
        server.request("initialize", {"capabilities": {}, "rootUri": uri(root)})
        server.notify("initialized", {})
        start = time.perf_counter()
        server.notify(
            "textDocument/didOpen",
            {"textDocument": {"uri": uri(path), "languageId": "typescriptreact", "version": 1, "text": text}},
        )
        at, built = server.until(lambda m: m.get("method") == "typeslides/built")
        print(f"first build: {1000 * (at - start):.0f} ms, version {built['params']['version']}")
        version = built["params"]["version"]
        doc = {"uri": uri(path)}

        # A: a tag being typed: `<` on a line of its own before the file's last closing tag,
        # which leaves the file not parsing while the completion is asked.
        close = text.rfind("</")
        line = position(text, close)
        server.notify("textDocument/didChange", {"textDocument": {"uri": uri(path), "version": 2},
                                                 "contentChanges": [{"range": {"start": line, "end": line}, "text": "<\n"}]})
        child = {"line": line["line"], "character": line["character"] + 1}
        answers = [server.request("textDocument/completion", {"textDocument": doc, "position": child})
                   for _ in range(args.rounds)]
        items = len((answers[-1][0] or {}).get("items", []))
        if items == 0:
            sys.exit("the completion at the child position answered nothing")
        report(f"A completion after `<` ({items} items)", [t for _, t in answers])
        a2 = [server.request("typeslides/allowedChildren", {"textDocument": doc, "position": child})[1]
              for _ in range(args.rounds)]
        report("A allowedChildren", a2)
        server.notify("textDocument/didChange", {"textDocument": {"uri": uri(path), "version": 3},
                                                 "contentChanges": [{"range": {"start": line, "end": {"line": line["line"] + 1, "character": 0}}, "text": ""}]})
        version += 2
        server.until(lambda m: m.get("method") == "typeslides/built" and m["params"]["version"] >= version)
        # B: the slide's layout id where the file writes one, and hover on the file's second
        # element.
        if 'layout="' in text:
            lay = text.find('layout="') + len('layout="')
            answers = [server.request("textDocument/completion", {"textDocument": doc, "position": position(text, lay)})
                       for _ in range(args.rounds)]
            if not (answers[-1][0] or {}).get("items"):
                sys.exit("the layout id completion answered nothing")
            report("B completion (layout id)", [t for _, t in answers])
        first_tag = text.find("<", text.find("(\n") if "(\n" in text else 0)
        hov = text.find("<", first_tag + 1) + 1
        answers = [server.request("textDocument/hover", {"textDocument": doc, "position": position(text, hov)})
                   for _ in range(args.rounds)]
        if not answers[-1][0]:
            sys.exit("the hover answered nothing")
        report("B hover", [t for _, t in answers])

        # C: one character of the slide's first text written and taken back, each built:
        # the evaluated tree changes, so the deck is built and laid out again.
        c = []
        doc_version = 3
        first = text.find(">", hov) + 1
        at = position(text, first)
        for i in range(max(4, args.rounds // 4)):
            insert = i % 2 == 0
            change = (
                {"range": {"start": at, "end": at}, "text": "X"}
                if insert
                else {"range": {"start": at, "end": {"line": at["line"], "character": at["character"] + 1}}, "text": ""}
            )
            doc_version += 1
            version += 1
            start = time.perf_counter()
            server.notify("textDocument/didChange", {"textDocument": {"uri": uri(path), "version": doc_version},
                                                     "contentChanges": [change]})
            # The build's diagnostics are published just before its typeslides/built.
            at_built, built = server.until(
                lambda m: m.get("method") == "typeslides/built" and m["params"]["version"] >= version
            )
            c.append((at_built - start, built["params"]["errors"]))
        report("C edit to diagnostics (150 ms pause included)", [t for t, _ in c])
        # An edit that leaves the deck failing stops before the layout and the review, so
        # the two arms are reported apart.
        for name, arm in (("building", [t for t, e in c if e == 0]), ("failing", [t for t, e in c if e > 0])):
            if arm:
                report(f"C {name} arm", arm)
        server.request("shutdown", None)
        server.notify("exit", None)
        server.proc.wait(timeout=60)


if __name__ == "__main__":
    main()
