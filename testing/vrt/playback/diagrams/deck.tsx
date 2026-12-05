// The diagrams of the playback-graphics deck (../make_deck.py --graphics reads their parts from
// this deck's export): a list with sub-items, built by element and by level, and a process,
// built by element, each in a frame of its own slide.
import { Presentation, Slide, SmartArt } from "@typeslides/components";
import { ProbeMaster } from "./master";

const frame = { x: "762000emu", y: "762000emu", width: "10668000emu", height: "5334000emu" };
const list = [
  { text: "Plan", items: ["Plan one", "Plan two"] },
  { text: "Build", items: ["Build one", "Build two"] },
];

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }}>
    <ProbeMaster />
    <Slide layout="blank" key="list">
      <SmartArt key="d" frame={frame} layout="list" items={list} />
    </Slide>
    <Slide layout="blank" key="process">
      <SmartArt key="d" frame={frame} layout="process" items={["Plan", "Build", "Check"]} />
    </Slide>
  </Presentation>
);
