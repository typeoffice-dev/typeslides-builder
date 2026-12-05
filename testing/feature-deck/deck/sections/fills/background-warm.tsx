// fills/background-warm: writer-08 slide 4 in place, with its FFF2CC background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="fills/background-warm"
    title="Warm background"
    lookAt="the warm FFF2CC background behind the words"
    background="#FFF2CC"
  >
    <Shape frame={moved({ x: 457200, y: 1828800, width: 8229600, height: 1371600 }, 0, 0)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "BF8F00" } }, sz: 3600 }, t: "Warm Background" }] }] }} />
  </CheckSlide>
);
