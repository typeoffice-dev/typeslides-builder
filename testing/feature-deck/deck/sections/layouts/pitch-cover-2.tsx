// layouts/pitch-cover-2: writer-sample slide 1, moved down by 106 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="layouts/pitch-cover-2"
    title="Cover on a white background"
    lookAt="the large name, the subtitle and the rule below them"
  >
    <Shape frame={moved({ x: 457200, y: 457200, width: 8229600, height: 1371600 }, 0, 1009650)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "4472C4" } }, sz: 4800 }, t: "deckmint" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 2286000, width: 8229600, height: 914400 }, 0, 1009650)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { sz: 2400 }, t: "A Rust port of PptxGenJS" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3657600, width: 8229600, height: 91440 }, 0, 1009650)} geometry="rect" fill="#4472C4" />
  </CheckSlide>
);
