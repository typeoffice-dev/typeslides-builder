"""Reads every node's baselines as PowerPoint drew the SmartArt, the same body in a text box, and the
same body in a text box with `compatLnSpc="1"`.

Usage: python3 -I read.py <nodes.json> <render out dir> <readings.json>
Needs pdftocairo on PATH. Baselines are in points below the node's txXfrm top, on the PDF's grid of
0.24 pt. Each node also carries its body as the renderer needs it: the box, insets, anchor and every
paragraph's level, indents, spacing, bullet and runs.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

NODES, OUT, DEST = sys.argv[1], sys.argv[2], sys.argv[3]
META = json.load(open(NODES))
USE = re.compile(r'<use[^>]*?x="([-\d.]+)"[^>]*?y="([-\d.]+)"')
A = "{http://schemas.openxmlformats.org/drawingml/2006/main}"
FACES = {"calibri": "Calibri", "arial": "Arial", "aptos": "Aptos", "yugothic": "Yu Gothic",
         "candara": "Candara", "malgun": "Malgun Gothic", "meiryo": "Meiryo", "times": "Times New Roman",
         "verdana": "Verdana", "tahoma": "Tahoma", "msgothic": "MS Gothic", "batang": "Batang",
         "yahei": "Microsoft YaHei", "gulim": "Gulim"}
# The mixed deck's face pairs (pairs.py): the minor Latin face and the minor East Asian face.
PAIRS = {"calibri-malgun": ("Calibri", "Malgun Gothic"), "arial-meiryo": ("Arial", "Meiryo"),
         "candara-yugothic": ("Candara", "Yu Gothic"), "times-yahei": ("Times New Roman", "Microsoft YaHei"),
         "bauhaus-mingliu": ("Bauhaus 93", "MingLiU"), "gabriola-mingliu": ("Gabriola", "MingLiU"),
         "bauhaus-batang": ("Bauhaus 93", "Batang"), "calibri-meiryo": ("Calibri", "Meiryo"),
         "arial-yugothic": ("Arial", "Yu Gothic"), "arial-malgun": ("Arial", "Malgun Gothic"),
         "yugothic-yugothic": ("Yu Gothic", "Yu Gothic"), "meiryo-meiryo": ("Meiryo", "Meiryo"),
         "yahei-yahei": ("Microsoft YaHei", "Microsoft YaHei"), "calibri-calibri": ("Calibri", "Calibri")}


def origins(deck, page):
    with tempfile.TemporaryDirectory() as tmp:
        svg = os.path.join(tmp, "page.svg")
        subprocess.run(["pdftocairo", "-svg", "-f", str(page), "-l", str(page),
                        os.path.join(OUT, deck, "deck.pdf"), svg], check=True)
        return [(float(x), float(y)) for x, y in USE.findall(open(svg).read())]


def baselines(points, node):
    ys = sorted(y for x, y in points if node["x"] - 1 <= x <= node["x"] + node["w"] + 1)
    out = []
    for y in ys:
        if node["top"] - 2 <= y <= node["top"] + node["h"] + 2 and not (out and abs(out[-1] - y) < 0.2):
            out.append(y)
    return [round(y - node["top"], 2) for y in out]


def pct(el, tag):
    """A spacing child's percent, or its points as {"pts": ...}; None when absent."""
    node = el.find(f"{A}{tag}") if el is not None else None
    if node is None:
        return None
    if node.find(f"{A}spcPct") is not None:
        return int(node.find(f"{A}spcPct").get("val")) / 1000
    return {"pts": int(node.find(f"{A}spcPts").get("val")) / 100}


def body_of(xml):
    root = ET.fromstring(f'<b xmlns:a="{A[1:-1]}">{xml}</b>')
    bp = root.find(f"{A}bodyPr")
    paras = []
    for p in root.findall(f"{A}p"):
        ppr = p.find(f"{A}pPr")
        get = (lambda k, d=None: ppr.get(k, d)) if ppr is not None else (lambda k, d=None: d)
        bullet = None
        if ppr is not None and ppr.find(f"{A}buChar") is not None:
            bullet = ppr.find(f"{A}buChar").get("char")
        runs = [{"text": r.find(f"{A}t").text or "", "sz": int(r.find(f"{A}rPr").get("sz")) / 100,
                 "kern": int(r.find(f"{A}rPr").get("kern", "0"))}
                for r in p.findall(f"{A}r")]
        end = p.find(f"{A}endParaRPr")
        paras.append({"lvl": int(get("lvl", "0")), "marL": int(get("marL", "0")), "indent": int(get("indent", "0")),
                      "algn": get("algn", "l"), "lnSpc": pct(ppr, "lnSpc"), "spcBef": pct(ppr, "spcBef"),
                      "spcAft": pct(ppr, "spcAft"), "bullet": bullet, "runs": runs,
                      "endSz": int(end.get("sz")) / 100 if end is not None and end.get("sz") else None})
    return {"lIns": int(bp.get("lIns")), "tIns": int(bp.get("tIns")), "rIns": int(bp.get("rIns")),
            "bIns": int(bp.get("bIns")), "anchor": bp.get("anchor"),
            "spcFirstLastPara": bp.get("spcFirstLastPara") == "1", "paragraphs": paras}


rows = []
for key, variants in META.items():
    for i, v in enumerate(variants):
        drawn = origins(key, i + 1)
        plain, compat = origins(key + "-copies", 2 * i + 1), origins(key + "-copies", 2 * i + 2)
        for node in v["nodes"]:
            face, ea = PAIRS.get(key, (FACES.get(key), None))
            row = {"face": face, **({"ea": ea} if ea else {}), "variant": v["variant"], "w": round(node["w"], 4), "h": round(node["h"], 4),
                   "smartart": baselines(drawn, node), "box": baselines(plain, node),
                   "compat": baselines(compat, node), "body": body_of(node["body"])}
            rows.append(row)
json.dump({"nodes": rows}, open(DEST, "w"), ensure_ascii=False, indent=1)
for r in rows:
    texts = "/".join(run["text"] for p in r["body"]["paragraphs"] for run in p["runs"])
    d = [round(a - b, 2) for a, b in zip(r["smartart"], r["box"])]
    c = [round(a - b, 2) for a, b in zip(r["smartart"], r["compat"])]
    flag = "" if len(r["smartart"]) == len(r["box"]) == len(r["compat"]) else " COUNT"
    print(r["face"], r["variant"], texts, r["body"]["anchor"], "box", d, "compat", c, flag)
