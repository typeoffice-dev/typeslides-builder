// text/runs-2: writer-features slide 1 without its title, moved down by 72 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/runs-2"
    title="Highlights and underlines on runs"
    lookAt="the highlight behind its words and each underline style under its run"
  >
    <Shape frame={moved({ x: 457200, y: 822960, width: 8229600, height: 548640 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ t: "Highlighted " }, { rPr: { b: true, highlight: { srgbClr: { val: "FFFF00" } } }, t: "yellow" }, { t: " and " }, { rPr: { b: true, highlight: { srgbClr: { val: "00FFFF" } } }, t: "cyan" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 1463040, width: 8229600, height: 457200 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "4472C4" } }, sz: 1600, u: "sng" }, t: "Underline sng" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 2011680, width: 8229600, height: 457200 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "4472C4" } }, sz: 1600, u: "dbl" }, t: "Underline dbl" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 2560320, width: 8229600, height: 457200 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "4472C4" } }, sz: 1600, u: "dash" }, t: "Underline dash" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3108960, width: 8229600, height: 457200 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "4472C4" } }, sz: 1600, u: "dotted" }, t: "Underline dotted" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3657600, width: 8229600, height: 457200 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "4472C4" } }, sz: 1600, u: "wavy" }, t: "Underline wavy" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 4206240, width: 8229600, height: 457200 }, 0, 685800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "4472C4" } }, sz: 1600, u: "heavy" }, t: "Underline heavy" }] }] }} />
  </CheckSlide>
);
