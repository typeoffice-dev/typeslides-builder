"""Writes the charts other than those of labels, each with the words PowerPoint drew in it, as the test of the charts reads them.

Usage: python3 -I charts.py <charts.json> <folder of the decks> <readings.json> ...

`texts` holds what several charts state, `charts` a chart each: its deck, the size of its frame in points, its part, in which
`§n§` stands for the text `n`, and its words without the blanks among them, the colour of those that are not black behind them
as `{RRGGBB}`.
"""

import collections
import json
import os
import re
import sys
import zipfile

GAP = re.compile(r"<-?\d+>")
TAG = re.compile(r"<[^>]*>[^<]*")
# The shortest run of tags worth a text of its own, and how often two runs stand beside each other to be read as one.
SHORTEST, OFTEN = 40, 30


def shared(parts):
    """The runs of tags that stand in several of `parts`, and each part with them named."""
    held = [TAG.findall(part) for part in parts]
    while True:
        beside = collections.Counter(pair for run in held for pair in zip(run, run[1:]))
        pair, times = beside.most_common(1)[0]
        if times < OFTEN:
            break
        for run in held:
            at = 0
            while at + 1 < len(run):
                if (run[at], run[at + 1]) == pair:
                    run[at : at + 2] = ["".join(pair)]
                at += 1
    count = collections.Counter(run for part in held for run in part if len(run) >= SHORTEST)
    texts = [run for run, times in count.items() if times > 1]
    named = {run: f"§{at}§" for at, run in enumerate(texts)}
    return texts, ["".join(named.get(run, run) for run in part) for part in held]


def words(chart):
    held = []
    for text, _, _, *colour in chart["words"]:
        text = GAP.sub("", text).replace(" ", "").replace("\u202f", "").replace("\u3000", "")
        if text:
            held.append(text + (f"{{{colour[0]}}}" if colour else ""))
    return held


def main():
    out, folder, readings = sys.argv[1], sys.argv[2], sys.argv[3:]
    charts, parts = [], []
    for path in readings:
        with open(path, encoding="utf-8") as file:
            decks = json.load(file)
        for deck, read in decks.items():
            if isinstance(read, dict):
                continue
            with zipfile.ZipFile(os.path.join(folder, f"{deck}.pptx")) as held:
                kind = "ppt/charts/chartEx" if "ppt/charts/chartEx1.xml" in held.namelist() else "ppt/charts/chart"
                for number, chart in enumerate(read, start=1):
                    part = held.read(f"{kind}{number}.xml").decode()
                    parts.append(part.split("?>", 1)[1].strip())
                    charts.append({"deck": deck[3:], "size": chart["size"], "words": words(chart)})
    texts, parts = shared(parts)
    for chart, part in zip(charts, parts):
        chart["part"] = part
    lines = ",\n".join(json.dumps(chart, ensure_ascii=False) for chart in charts)
    held = ",\n".join(json.dumps(text, ensure_ascii=False) for text in texts)
    with open(out, "w", encoding="utf-8") as file:
        file.write(f'{{"texts": [\n{held}\n],\n"charts": [\n{lines}\n]}}\n')
    print(f"{len(charts)} charts, {sum(len(chart['words']) for chart in charts)} words, {len(texts)} texts")


main()
