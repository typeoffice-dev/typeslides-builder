// layouts/report-cover: writer-31 slide 1, moved by 48, 58 px, on its dark background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="layouts/report-cover"
    title="Report cover"
    lookAt="the year above the full-width rule and the subtitle below it, on the dark background"
    background="#1B2A4A"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 0, y: 1828800, width: 9144000, height: 36576 }, 457200, 552450)} geometry="rect" fill="#4472C4" />
    <Shape frame={moved({ x: 914400, y: 914400, width: 7315200, height: 914400 }, 457200, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 4800 }, t: "Q4 2025" }] }] }} />
    <Shape frame={moved({ x: 914400, y: 2011680, width: 7315200, height: 731520 }, 457200, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "90A4AE" } }, sz: 2400 }, t: "Quarterly Business Report" }] }] }} />
  </CheckSlide>
);
