// fills/gradients-linear: writer-17 slide 1 without its title box, moved down by 20 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="fills/gradients-linear"
    title="Linear gradients"
    lookAt="stops, angles and dither"
  >
    <Shape frame={moved({ x: 457200, y: 1280160, width: 2560320, height: 1828800 }, 0, 190500)} geometry="roundRect" spPr={{ gradFill: { gsLst: { gs: [{ pos: 0, srgbClr: { val: "4472C4" } }, { pos: 100000, srgbClr: { val: "70AD47" } }] }, lin: { ang: 0, scaled: false }, rotWithShape: true } }} />
    <Shape frame={moved({ x: 3291840, y: 1280160, width: 2560320, height: 1828800 }, 0, 190500)} geometry="roundRect" spPr={{ gradFill: { gsLst: { gs: [{ pos: 0, srgbClr: { val: "ED7D31" } }, { pos: 100000, srgbClr: { val: "FFC000" } }] }, lin: { ang: 5400000, scaled: false }, rotWithShape: true } }} />
    <Shape frame={moved({ x: 6126480, y: 1280160, width: 2560320, height: 1828800 }, 0, 190500)} geometry="roundRect" spPr={{ gradFill: { gsLst: { gs: [{ pos: 0, srgbClr: { val: "9B59B6" } }, { pos: 50000, srgbClr: { val: "E74C3C" } }, { pos: 100000, srgbClr: { val: "F39C12" } }] }, lin: { ang: 2700000, scaled: false }, rotWithShape: true } }} />
  </CheckSlide>
);
