"""Writes the clipboard probe's deck folder into <job>/deck: testing/decks/quarterly with two
slides added after its own, `links` (two shapes and a connector glued to both by key, and a group holding the same three) and
`paste` (an empty slide the paste readings land on). run.sh builds it with `typeslides`.

    python3 -I make_deck.py <job>
"""

import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
QUARTERLY = os.path.join(HERE, "../../decks/quarterly")

LINKS = """import { Connector, Group, Slide, TextBox, Title } from "@typeslides/components";

export default function Links() {
  return (
    <Slide layout="title-content" key="links">
      <Title key="title">연결선</Title>
      <TextBox key="left" frame={{ x: "3cm", y: "6cm", width: "6cm", height: "3cm" }} geometry="rect"
               fill={{ scheme: "accent1" }}>왼쪽</TextBox>
      <TextBox key="right" frame={{ x: "20cm", y: "6cm", width: "6cm", height: "3cm" }} geometry="ellipse"
               fill={{ scheme: "accent2" }}>오른쪽</TextBox>
      <Connector key="link" frame={{ x: "9cm", y: "7.5cm", width: "11cm", height: "0cm" }}
                 geometry="straightConnector1" line={{ width: "1.5pt", color: "#7F7F7F" }}
                 from={{ shape: "left", site: 3 }} to={{ shape: "right", site: 2 }} />
      <Group key="pair" frame={{ x: "3cm", y: "11cm", width: "23cm", height: "3cm" }}>
        <TextBox key="start" frame={{ x: "3cm", y: "11cm", width: "6cm", height: "3cm" }} geometry="rect"
                 fill={{ scheme: "accent5" }}>시작</TextBox>
        <TextBox key="end" frame={{ x: "20cm", y: "11cm", width: "6cm", height: "3cm" }} geometry="rect"
                 fill={{ scheme: "accent6" }}>끝</TextBox>
        <Connector key="step" frame={{ x: "9cm", y: "12.5cm", width: "11cm", height: "0cm" }}
                   geometry="straightConnector1" line={{ width: "1.5pt", color: "#7F7F7F" }}
                   from={{ shape: "start", site: 3 }} to={{ shape: "end", site: 1 }} />
      </Group>
    </Slide>
  );
}
"""

PASTE = """import { Slide } from "@typeslides/components";

export default function Paste() {
  return <Slide layout="title-content" key="paste" />;
}
"""


def main(job):
    deck = os.path.join(job, "deck")
    if os.path.isdir(deck):
        shutil.rmtree(deck)
    shutil.copytree(QUARTERLY, deck, ignore=shutil.ignore_patterns("node_modules", ".typeslides"))
    with open(os.path.join(deck, "slides/links.tsx"), "w", encoding="utf-8") as f:
        f.write(LINKS)
    with open(os.path.join(deck, "slides/paste.tsx"), "w", encoding="utf-8") as f:
        f.write(PASTE)
    path = os.path.join(deck, "deck.tsx")
    with open(path, encoding="utf-8") as f:
        source = f.read()
    source = source.replace(
        'import Summary from "./slides/summary";',
        'import Summary from "./slides/summary";\nimport Links from "./slides/links";\n'
        'import Paste from "./slides/paste";',
    ).replace("      <Summary />\n", "      <Summary />\n      <Links />\n      <Paste />\n")
    if "<Paste />" not in source:
        sys.exit("deck.tsx no longer has the shape make_deck.py edits")
    with open(path, "w", encoding="utf-8") as f:
        f.write(source)


if __name__ == "__main__":
    main(sys.argv[1])
