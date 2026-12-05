// text/breaks-direction-tabs: writer-features slide 3 without its title, moved down by 72 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/breaks-direction-tabs"
    title="Soft breaks, direction, tab stops"
    lookAt="line breaks inside one paragraph, turned bodies (vert, vert270) and text at tab positions"
  >
    <Shape frame={moved({ x: 457200, y: 822960, width: 5943600, height: 1645920 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ choice: [{ r: { rPr: { sz: 1600 }, t: "Line 1 - first line of paragraph" } }, { br: true }, { r: { rPr: { solidFill: { srgbClr: { val: "4472C4" } }, sz: 1600 }, t: "Line 2 - soft break before this (same paragraph)" } }, { br: true }, { r: { rPr: { i: true, sz: 1600 }, t: "Line 3 - another soft break" } }] }] }} />
    <Shape frame={moved({ x: 6858000, y: 822960, width: 731520, height: 3200400 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { vert: "vert" }, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "C00000" } }, sz: 1600 }, t: "VERTICAL" }] }] }} />
    <Shape frame={moved({ x: 7772400, y: 822960, width: 822960, height: 3200400 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { vert: "vert270" }, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "4472C4" } }, sz: 1400 }, t: "vert270" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 2651760, width: 8229600, height: 457200 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { tabLst: { tab: [{ algn: "l", pos: 2743200 }, { algn: "r", pos: 5943600 }] } }, r: [{ rPr: { b: true, sz: 1600 }, t: "Name\tRole\tScore" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3108960, width: 8229600, height: 457200 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { tabLst: { tab: [{ algn: "l", pos: 2743200 }, { algn: "r", pos: 5943600 }] } }, r: [{ rPr: { sz: 1500 }, t: "Alice\tEngineer\t98" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3520440, width: 8229600, height: 457200 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { tabLst: { tab: [{ algn: "l", pos: 2743200 }, { algn: "r", pos: 5943600 }] } }, r: [{ rPr: { sz: 1500 }, t: "Bob\tDesigner\t87" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3931920, width: 8229600, height: 457200 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { tabLst: { tab: [{ algn: "l", pos: 2743200 }, { algn: "r", pos: 5943600 }] } }, r: [{ rPr: { sz: 1500 }, t: "Carol\tPM\t92" }] }] }} />
  </CheckSlide>
);
