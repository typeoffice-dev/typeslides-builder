// The deck PowerPoint lays out again for the SmartArt lines probe's fit readings: process SmartArts
// of one parent with four to eight sub-items in frames of several heights and widths, which set the size
// PowerPoint fits, and parents whose first line holds a Latin word and an East Asian word, with and
// without a space between them. K2 stands for an East Asian word: pairs.py writes one copy a face
// pair (its FIT pairs) as it does for mixed.tsx. run.sh exports it as it exports deck.tsx.
import { Presentation, Slide, SmartArt } from "@typeslides/components";
import { FeatureMaster } from "./masters/feature";
import { defaultTextStyle } from "./theme";

type Item = string | { text: string; items?: Item[] };

const X = 571500;
const Y = 457200;
const W = 8128000;
const SUBS = ["One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight"];

/** Variant name, frame height in EMU, items, frame width in EMU where not W. */
type Variant = [string, number, Item[], number?];
const kids = (n: number): Item[] => ["Plan", { text: "Build", items: SUBS.slice(0, n) }, "Ship"];
const VARIANTS: Variant[] = [
  ["k4", 5400000, kids(4)],
  ["k5", 5400000, kids(5)],
  ["k6", 5400000, kids(6)],
  ["k7", 5400000, kids(7)],
  ["k8", 5400000, kids(8)],
  ["k7a", 4700000, kids(7)],
  ["k7b", 6100000, kids(7)],
  ["one", 4000000, ["Plan", { text: "Build K2", items: ["Draft", "Review", "Test"] }, "Ship"]],
  ["one37", 3700000, ["Plan", { text: "Build K2", items: ["Draft", "Review", "Test"] }, "Ship"]],
  ["one43", 4300000, ["Plan", { text: "Build K2", items: ["Draft", "Review", "Test"] }, "Ship"]],
  ["nosp", 4000000, ["Plan", { text: "BuildK2", items: ["Draft", "Review", "Test"] }, "Ship"]],
  ["go", 4000000, ["Plan", { text: "Go K2", items: ["Draft", "Review", "Test"] }, "Ship"]],
  // Seven sub-items in nodes of other widths: frames 6000000 and 10000000 EMU wide, and two items.
  ["w6", 5400000, kids(7), 6000000],
  ["w10", 6400000, kids(7), 10000000],
  ["n2", 5400000, ["Plan", { text: "Build", items: SUBS.slice(0, 7) }]],
  ["n2w", 6400000, ["Plan", { text: "Build", items: SUBS.slice(0, 7) }], 10000000],
];

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }} defaultTextStyle={defaultTextStyle}>
    <FeatureMaster />
    {VARIANTS.map(([name, height, items, width = W]) => (
      <Slide key={name} layout="check">
        <SmartArt name={name} frame={{ x: `${X}emu`, y: `${Y}emu`, width: `${width}emu`, height: `${height}emu` }} layout="process" items={items} />
      </Slide>
    ))}
  </Presentation>
);
