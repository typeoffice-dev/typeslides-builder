// layouts/pitch-cover: writer-30 slide 1 (its bar moved by 48, 154 px, its text by 48, -60 px) and slide 5's line (moved by 48, 120 px), on the deck's dark background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="layouts/pitch-cover"
    title="Cover with a dark background"
    lookAt="the bar, the large name and the tagline, and the closing line below them, in their colours on the dark background"
    background="#0B1F3A"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 0, y: 0, width: 9144000, height: 91440 }, 457200, 1466850)} geometry="rect" fill="#00B4D8" />
    <Shape frame={moved({ x: 914400, y: 2194560, width: 7315200, height: 1097280 }, 457200, -571500)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 5400 }, t: "Northwind" }] }] }} />
    <Shape frame={moved({ x: 914400, y: 3291840, width: 7315200, height: 548640 }, 457200, -571500)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "90E0EF" } }, sz: 2000 }, t: "Logistics that plans itself" }] }] }} />
    <Shape frame={moved({ x: 914400, y: 2194560, width: 7315200, height: 1280160 }, 457200, 1143000)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 3600 }, t: "Raising 4M to open three markets" }] }] }} />
  </CheckSlide>
);
