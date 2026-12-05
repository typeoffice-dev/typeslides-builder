// fills/gradients-path: writer-17 slide 2 without its title box, moved down by 20 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="fills/gradients-path"
    title="Path gradients"
    lookAt="circle and rectangle path gradients"
  >
    <Shape frame={moved({ x: 457200, y: 1280160, width: 3840480, height: 2743200 }, 0, 190500)} geometry="roundRect" spPr={{ gradFill: { gsLst: { gs: [{ pos: 0, srgbClr: { val: "FFFFFF" } }, { pos: 100000, srgbClr: { val: "1B2838" } }] }, path: { fillToRect: { b: 50000, l: 50000, r: 50000, t: 50000 }, path: "circle" }, rotWithShape: true } }} />
    <Shape frame={moved({ x: 4846320, y: 1280160, width: 3840480, height: 2743200 }, 0, 190500)} geometry="roundRect" spPr={{ gradFill: { gsLst: { gs: [{ pos: 0, srgbClr: { val: "FFC000" } }, { pos: 60000, srgbClr: { val: "ED7D31" } }, { pos: 100000, srgbClr: { val: "C00000" } }] }, path: { fillToRect: { b: 50000, l: 50000, r: 50000, t: 50000 }, path: "circle" }, rotWithShape: true } }} />
  </CheckSlide>
);
