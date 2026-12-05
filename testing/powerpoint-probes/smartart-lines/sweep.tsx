// The deck PowerPoint lays out again for the SmartArt lines probe's sweep readings: the fit deck's
// `one` (a parent whose first line holds a Latin word and an East Asian word) in frames whose node
// text rectangles run from 241 to 289 pt tall in steps of 2 pt, and a parent of one sub-item in
// frames whose text rectangles run from 180 to 230 pt in steps of 2.5 pt, so the size PowerPoint
// fits steps through several points. K2 stands for an East Asian word: pairs.py writes one copy a
// face pair (its SWEEP pairs). run.sh exports it as it exports deck.tsx.
import { Presentation, Slide, SmartArt } from "@typeslides/components";
import { FeatureMaster } from "./masters/feature";
import { defaultTextStyle } from "./theme";

type Item = string | { text: string; items?: Item[] };

const X = 571500;
const Y = 457200;
const W = 8128000;
const ONE: Item[] = ["Plan", { text: "Build K2", items: ["Draft", "Review", "Test"] }, "Ship"];
const KIDS1: Item[] = ["Plan", { text: "Build", items: ["Draft"] }, "Ship"];

/** Variant name, frame height in EMU, items. */
type Variant = [string, number, Item[]];
const VARIANTS: Variant[] = [
  ["one241", 3287522, ONE],
  ["one243", 3312922, ONE],
  ["one245", 3338322, ONE],
  ["one247", 3363722, ONE],
  ["one249", 3389122, ONE],
  ["one251", 3414522, ONE],
  ["one253", 3439922, ONE],
  ["one255", 3465322, ONE],
  ["one257", 3490722, ONE],
  ["one259", 3516122, ONE],
  ["one261", 3541522, ONE],
  ["one263", 3566922, ONE],
  ["one265", 3592322, ONE],
  ["one267", 3617722, ONE],
  ["one269", 3643122, ONE],
  ["one271", 3668522, ONE],
  ["one273", 3693922, ONE],
  ["one275", 3719322, ONE],
  ["one277", 3744722, ONE],
  ["one279", 3770122, ONE],
  ["one281", 3795522, ONE],
  ["one283", 3820922, ONE],
  ["one285", 3846322, ONE],
  ["one287", 3871722, ONE],
  ["one289", 3897122, ONE],
  ["kids1_1800", 2512822, KIDS1],
  ["kids1_1825", 2544572, KIDS1],
  ["kids1_1850", 2576322, KIDS1],
  ["kids1_1875", 2608072, KIDS1],
  ["kids1_1900", 2639822, KIDS1],
  ["kids1_1925", 2671572, KIDS1],
  ["kids1_1950", 2703322, KIDS1],
  ["kids1_1975", 2735072, KIDS1],
  ["kids1_2000", 2766822, KIDS1],
  ["kids1_2025", 2798572, KIDS1],
  ["kids1_2050", 2830322, KIDS1],
  ["kids1_2075", 2862072, KIDS1],
  ["kids1_2100", 2893822, KIDS1],
  ["kids1_2125", 2925572, KIDS1],
  ["kids1_2150", 2957322, KIDS1],
  ["kids1_2175", 2989072, KIDS1],
  ["kids1_2200", 3020822, KIDS1],
  ["kids1_2225", 3052572, KIDS1],
  ["kids1_2250", 3084322, KIDS1],
  ["kids1_2275", 3116072, KIDS1],
  ["kids1_2300", 3147822, KIDS1],
];

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }} defaultTextStyle={defaultTextStyle}>
    <FeatureMaster />
    {VARIANTS.map(([name, height, items]) => (
      <Slide key={name} layout="check">
        <SmartArt name={name} frame={{ x: `${X}emu`, y: `${Y}emu`, width: `${W}emu`, height: `${height}emu` }} layout="process" items={items} />
      </Slide>
    ))}
  </Presentation>
);
