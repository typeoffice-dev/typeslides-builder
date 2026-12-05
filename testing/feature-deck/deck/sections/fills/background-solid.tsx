// fills/background-solid: writer-08 slide 1 in place, with its 1B2838 background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="fills/background-solid"
    title="Solid background"
    lookAt="the slide background behind the title"
    background="#1B2838"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 457200, y: 1828800, width: 8229600, height: 1371600 }, 0, 0)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 4000 }, t: "Dark Background" }] }] }} />
  </CheckSlide>
);
