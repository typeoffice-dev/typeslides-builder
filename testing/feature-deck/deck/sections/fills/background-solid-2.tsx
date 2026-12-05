// fills/background-solid-2: writer-sample slide 3 in place, with its 1F3864 background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="fills/background-solid-2"
    title="Solid background, sample deck"
    lookAt="the navy slide background behind the title and the words"
    background="#1F3864"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 457200, y: 1828800, width: 8229600, height: 1371600 }, 0, 0)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 4000 }, t: "Dark Slide" }] }] }} />
  </CheckSlide>
);
