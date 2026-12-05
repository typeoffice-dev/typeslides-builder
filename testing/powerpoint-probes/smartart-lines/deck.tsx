// The deck PowerPoint lays out again for the SmartArt lines probe: one process SmartArt a slide,
// varying the item count, the sub-item count, the lines of a sub-item and the frame (which sets the
// size the layout chooses), two list SmartArts, and six whose texts faces.py formats. run.sh exports it with the feature deck's
// theme.ts and masters/ beside it, then sets the theme's minor font to each face of faces.py.
import { Presentation, Slide, SmartArt } from "@typeslides/components";
import { FeatureMaster } from "./masters/feature";
import { defaultTextStyle } from "./theme";

type Item = string | { text: string; items?: Item[] };

const X = 571500;
const Y = 457200;

/** Variant name, layout, frame width and height in EMU, items. */
type Variant = [string, "process" | "list", number, number, Item[]];
const FORMATTED: Item[] = ["Plan", { text: "Build", items: ["Draft", "Review", "Test"] }, "Ship"];
const VARIANTS: Variant[] = [
  ["base", "process", 8128000, 2743200, ["Plan", { text: "Build", items: ["Draft", "Review"] }, "Ship"]],
  ["short", "process", 8128000, 1800000, ["Plan", { text: "Build", items: ["Draft", "Review"] }, "Ship"]],
  ["tall", "process", 8128000, 4000000, ["Plan", { text: "Build", items: ["Draft", "Review"] }, "Ship"]],
  ["items2", "process", 8128000, 2743200, ["Plan", { text: "Build", items: ["Draft", "Review"] }]],
  ["items5", "process", 11049000, 2743200, ["Plan", { text: "Build", items: ["Draft", "Review"] }, "Test", "Ship", "Run"]],
  ["kids1", "process", 8128000, 2743200, ["Plan", { text: "Build", items: ["Draft"] }, "Ship"]],
  ["kids4", "process", 8128000, 4000000, ["Plan", { text: "Build", items: ["Draft", "Review", "Test", "Fix"] }, "Ship"]],
  ["kids7", "process", 8128000, 5400000, ["Plan", { text: "Build", items: ["One", "Two", "Three", "Four", "Five", "Six", "Seven"] }, "Ship"]],
  ["wrapped", "process", 8128000, 4000000, ["Plan", { text: "Build", items: ["Draft the plan in full", "Review and approve it"] }, "Ship"]],
  ["parents", "process", 8128000, 4000000, [{ text: "Plan the work", items: ["Scope"] }, { text: "Build", items: ["Draft", "Review"] }, { text: "Ship", items: ["Test", "Release"] }]],
  ["list", "list", 8128000, 4000000, [{ text: "Plan", items: ["Scope", "Budget"] }, "Build", { text: "Ship", items: ["Release"] }]],
  ["list6", "list", 11049000, 5400000, ["One", { text: "Two", items: ["Two a", "Two b", "Two c"] }, "Three", "Four", { text: "Five", items: ["Five a"] }, "Six"]],
  // faces.py gives these slides' texts explicit spacing and sizes (its FORMATS).
  ...(["f100", "f80", "f150", "faft", "fsizes", "f40"].map((name) => [name, "process", 8128000, 5400000, FORMATTED]) as Variant[]),
];

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }} defaultTextStyle={defaultTextStyle}>
    <FeatureMaster />
    {VARIANTS.map(([name, layout, width, height, items]) => (
      <Slide key={name} layout="check">
        <SmartArt name={name} frame={{ x: `${X}emu`, y: `${Y}emu`, width: `${width}emu`, height: `${height}emu` }} layout={layout} items={items} />
      </Slide>
    ))}
  </Presentation>
);
