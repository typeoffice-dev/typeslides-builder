// shapes/rotated: writer/12_new_features slide 1, moved by 160 px right and 58 px down
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="shapes/rotated"
    title="A rotated shape"
    lookAt="the shape and its words turned together, beside an outline, a dashed outline and a hidden shape that is not drawn"
  >
    <Shape name="Card" frame={moved({ x: 457200, y: 1371600, width: 2286000, height: 1828800 }, 1524000, 552450)} geometry="rect" fill="#FFFFFF" line={{ width: 38100, color: "#4472C4" }} nvSpPr={{ cNvPr: { descr: "A white card with a blue edge" } }} />
    <Shape frame={moved({ x: 3200400, y: 1371600, width: 2286000, height: 1828800 }, 1524000, 552450)} geometry="roundRect" spPr={{ ln: { prstDash: { val: "dash" }, solidFill: { srgbClr: { val: "ED7D31" } }, w: 28575 } }} />
    <Shape frame={moved({ x: 5943600, y: 1371600, width: 2286000, height: 1828800, rotation: 19800000 }, 1524000, 552450)} geometry="rect" fill="#70AD47" txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "Rotated" }] }] }} />
    <Shape name="Not shown" frame={moved({ x: 457200, y: 3657600, width: 1828800, height: 914400 }, 1524000, 552450)} geometry="rect" fill="#A9A9A9" nvSpPr={{ cNvPr: { hidden: true } }} />
  </CheckSlide>
);
