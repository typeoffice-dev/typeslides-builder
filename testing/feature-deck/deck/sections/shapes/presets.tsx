// shapes/presets: writer/02_shapes slide 1, moved by 160 px right and 10 px down
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="shapes/presets"
    title="Preset shapes"
    lookAt="solid and gradient fills, outer and inner shadows, a rotated triangle and a linked ellipse"
  >
    <Shape frame={moved({ x: 457200, y: 1371600, width: 2286000, height: 1828800 }, 1524000, 95250)} geometry="rect" fill="#4472C4" spPr={{ effectLst: { outerShdw: { algn: "b", blurRad: 76200, dir: 2700000, dist: 50800, rotWithShape: false, srgbClr: { alpha: [{ val: 40000 }], val: "000000" } } } }} />
    <Shape frame={moved({ x: 3200400, y: 1371600, width: 2286000, height: 1828800 }, 1524000, 95250)} geometry="roundRect" spPr={{ gradFill: { gsLst: { gs: [{ pos: 0, srgbClr: { val: "4472C4" } }, { pos: 100000, srgbClr: { val: "70AD47" } }] }, lin: { ang: 5400000, scaled: false }, rotWithShape: true } }} />
    <Shape frame={moved({ x: 5943600, y: 1371600, width: 2286000, height: 1828800 }, 1524000, 95250)} geometry="ellipse" fill="#ED7D31" nvSpPr={{ cNvPr: { hlinkClick: { rId: "https://github.com", tooltip: "GitHub" } } }} />
    <Shape frame={moved({ x: 1828800, y: 3108960, width: 1828800, height: 1828800, rotation: 2700000 }, 1524000, 95250)} geometry="triangle" fill="#A9D18E" />
    <Shape frame={moved({ x: 5029200, y: 3108960, width: 1828800, height: 1828800 }, 1524000, 95250)} geometry="diamond" fill="#FFC000" spPr={{ effectLst: { innerShdw: { blurRad: 101600, dir: 0, dist: 0, srgbClr: { val: "000000" } } } }} />
  </CheckSlide>
);
