// motion/transition-blinds: writer-18 slide 9 (moved by 48, 154 px) with its blinds transition and background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="motion/transition-blinds"
    title="A slide with a blinds transition"
    lookAt="the static slide: the amber bar, the counter and the word on the dark background"
    background="#0D1117"
    textColor="#FFFFFF"
    transition={{ advTm: "3000", blinds: true, spd: "med" }}
  >
    <Shape frame={moved({ x: 0, y: 0, width: 9144000, height: 73152 }, 457200, 1466850)} geometry="rect" fill="#F39C12" />
    <Shape frame={moved({ x: 457200, y: 274320, width: 8229600, height: 457200 }, 457200, 1466850)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "r" }, r: [{ rPr: { solidFill: { srgbClr: { val: "8B949E" } }, sz: 1200 }, t: "9 / 10" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 2377440, width: 8229600, height: 1280160 }, 457200, 1466850)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 5400 }, t: "Blinds" }] }] }} />
  </CheckSlide>
);
