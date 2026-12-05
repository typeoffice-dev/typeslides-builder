// text/runs: writer-03 rich text runs and writer-01 heading, each frame moved by whole pixels
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/runs"
    title="Run formatting"
    lookAt="bold, italic, colour, glow, highlight, and raised and lowered runs at two thirds of their size"
  >
    <Shape frame={moved({ x: 457200, y: 1371600, width: 8229600, height: 1371600 }, 0, 114300)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FF0000" } }, sz: 2000 }, t: "Bold red " }, { rPr: { i: true, solidFill: { srgbClr: { val: "4472C4" } }, sz: 2000 }, t: "italic blue " }, { rPr: { effectLst: { glow: { rad: 101600, srgbClr: { alpha: [{ val: 70000 }], val: "FFC000" } } }, sz: 2400 }, t: "with glow" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3200400, width: 8229600, height: 914400 }, 0, -228600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { tabLst: { tab: [{ algn: "ctr", pos: 2743200 }, { algn: "r", pos: 5486400 }] } }, r: [{ t: "Left\tCenter\tRight" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 4114800, width: 8229600, height: 914400 }, 0, -228600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { sz: 2400 }, t: "H" }, { rPr: { baseline: -25000, sz: 2400 }, t: "2" }, { rPr: { sz: 2400 }, t: "O  +  E=mc" }, { rPr: { baseline: 30000, sz: 2400 }, t: "2" }] }] }} />
    <Shape frame={moved({ x: 914400, y: 1828800, width: 7315200, height: 1828800 }, 0, 2971800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "4472C4" } }, sz: 4400 }, t: "Hello, World!" }] }] }} />
  </CheckSlide>
);
