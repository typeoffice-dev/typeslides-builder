// text-effects/glow-outline: writer-features slide 2 without its title box, moved down by 39 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text-effects/glow-outline"
    title="Glow and outline"
    lookAt="a glowing heading and outlined text"
  >
    <Shape frame={moved({ x: 457200, y: 1097280, width: 8229600, height: 1097280 }, 0, 371475)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, effectLst: { glow: { rad: 152400, srgbClr: { alpha: [{ val: 70000 }], val: "4472C4" } } }, solidFill: { srgbClr: { val: "4472C4" } }, sz: 4000 }, t: "Glowing heading" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 2377440, width: 8229600, height: 1097280 }, 0, 371475)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, ln: { solidFill: { srgbClr: { val: "2E4057" } }, w: 12700 }, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 4000 }, t: "Outlined heading" }] }] }} />
  </CheckSlide>
);
