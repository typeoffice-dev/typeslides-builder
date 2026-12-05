// fills/background-blue: writer-08 slide 2 in place, with its 4472C4 background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="fills/background-blue"
    title="Solid blue background"
    lookAt="the solid 4472C4 background behind the black words"
    background="#4472C4"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 457200, y: 1828800, width: 8229600, height: 1371600 }, 0, 0)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "000000" } }, sz: 3200 }, t: "Semi-transparent Blue" }] }] }} />
  </CheckSlide>
);
