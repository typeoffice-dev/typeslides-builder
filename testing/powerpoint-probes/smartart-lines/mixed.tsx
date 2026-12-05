// The deck PowerPoint lays out again for the SmartArt lines probe's mixed faces: process SmartArts
// whose node lines hold Latin words, East Asian words or both, so one line takes its glyphs from the
// theme's minor Latin face and its minor East Asian face at once. K1 to K5 stand for East Asian words:
// pairs.py writes one copy a face pair, the theme's minor Latin and East Asian fonts set to the pair
// and K1 to K5 set to words of the pair's script. run.sh exports it as it exports deck.tsx.
import { Presentation, Slide, SmartArt } from "@typeslides/components";
import { FeatureMaster } from "./masters/feature";
import { defaultTextStyle } from "./theme";

type Item = string | { text: string; items?: Item[] };

const X = 571500;
const Y = 457200;

/** Variant name, frame width and height in EMU, items. */
type Variant = [string, number, number, Item[]];
const VARIANTS: Variant[] = [
  // Every line Latin, then every line East Asian.
  ["lat", 8128000, 2743200, ["Plan", { text: "Build", items: ["Draft", "Review"] }, "Ship"]],
  ["ea", 8128000, 2743200, ["K1", { text: "K2", items: ["K3", "K4"] }, "K5"]],
  // Every line both, Latin first, then East Asian first.
  ["mixle", 8128000, 2743200, ["Plan K1", { text: "Build K2", items: ["Draft K3", "Review K4"] }, "Ship K5"]],
  ["mixel", 8128000, 2743200, ["K1 Plan", { text: "K2 Build", items: ["K3 Draft", "K4 Review"] }, "K5 Ship"]],
  // Lines of one script each, the scripts alternating within a node.
  ["alt", 8128000, 4000000, ["Plan", { text: "K2", items: ["Draft", "K3", "Review", "K4"] }, "Ship"]],
  ["alt2", 8128000, 4000000, ["K1", { text: "Build", items: ["K3", "Draft", "K4", "Review"] }, "K5"]],
  // One East Asian word among Latin ones on the node's first line only.
  ["one", 8128000, 4000000, ["Plan", { text: "Build K2", items: ["Draft", "Review", "Test"] }, "Ship"]],
];

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }} defaultTextStyle={defaultTextStyle}>
    <FeatureMaster />
    {VARIANTS.map(([name, width, height, items]) => (
      <Slide key={name} layout="check">
        <SmartArt name={name} frame={{ x: `${X}emu`, y: `${Y}emu`, width: `${width}emu`, height: `${height}emu` }} layout="process" items={items} />
      </Slide>
    ))}
  </Presentation>
);
