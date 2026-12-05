// shapes/custom-dashes: custom-dash-hsl slide 1, moved by -12 px right and 124 px down; the last shape moves to a fourth column beside the first red one
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="shapes/custom-dashes"
    title="Custom dashes and HSL colours"
    lookAt="dash phases on straight and curved outlines, an empty dash list, hsl fills, outline and gradient, clamped saturation"
  >
    <Shape name="dash four one" frame={moved({ x: 571500, y: 381000, width: 2286000, height: 1143000 }, -114300, 1181100)} geometry="rect" fill="#FFF2CC" spPr={{ ln: { custDash: { ds: [{ d: 400000, sp: 100000 }] }, solidFill: { srgbClr: { val: "1F3864" } }, w: 57150 } }} />
    <Shape name="dash long short short" frame={moved({ x: 3429000, y: 381000, width: 2286000, height: 1143000 }, -114300, 1181100)} geometry="roundRect" fill="#FFF2CC" spPr={{ ln: { custDash: { ds: [{ d: 800000, sp: 200000 }, { d: 100000, sp: 200000 }, { d: 100000, sp: 200000 }] }, solidFill: { srgbClr: { val: "1F3864" } }, w: 57150 } }} />
    <Shape name="dash two two wide" frame={moved({ x: 6286500, y: 381000, width: 2286000, height: 1143000 }, -114300, 1181100)} geometry="ellipse" fill="#FFF2CC" spPr={{ ln: { custDash: { ds: [{ d: 200000, sp: 200000 }] }, solidFill: { srgbClr: { val: "1F3864" } }, w: 114300 } }} />
    <Shape name="empty custom dash" frame={moved({ x: 571500, y: 1905000, width: 2286000, height: 1143000 }, -114300, 1181100)} geometry="rect" fill="#FFF2CC" spPr={{ ln: { custDash: true, solidFill: { srgbClr: { val: "1F3864" } }, w: 57150 } }} />
    <Shape name="hsl red" frame={moved({ x: 3429000, y: 1905000, width: 2286000, height: 1143000 }, -114300, 1181100)} geometry="rect" spPr={{ solidFill: { hslClr: { hue: 0, lum: 50000, sat: 100000 } } }} />
    <Shape name="hsl blue" frame={moved({ x: 6286500, y: 1905000, width: 2286000, height: 1143000 }, -114300, 1181100)} geometry="rect" spPr={{ solidFill: { hslClr: { hue: 12600000, lum: 50000, sat: 100000 } } }} />
    <Shape name="hsl with alpha" frame={moved({ x: 571500, y: 3429000, width: 2286000, height: 1143000 }, -114300, 1181100)} geometry="rect" spPr={{ solidFill: { hslClr: { alpha: [{ val: 50000 }], hue: 4800000, lum: 40000, sat: 60000 } } }} />
    <Shape name="hsl outline" frame={moved({ x: 3429000, y: 3429000, width: 2286000, height: 1143000 }, -114300, 1181100)} geometry="rect" fill="none" spPr={{ ln: { solidFill: { hslClr: { hue: 16200000, lum: 25000, sat: 100000 } }, w: 76200 } }} />
    <Shape name="hsl gradient" frame={moved({ x: 6286500, y: 3429000, width: 2286000, height: 1143000 }, -114300, 1181100)} geometry="rect" spPr={{ gradFill: { gsLst: { gs: [{ hslClr: { hue: 0, lum: 50000, sat: 100000 }, pos: 0 }, { hslClr: { hue: 7200000, lum: 50000, sat: 100000 }, pos: 100000 }] }, lin: { ang: 0, scaled: false } } }} />
    <Shape name="hsl saturation clamped" frame={moved({ x: 571500, y: 4953000, width: 2286000, height: 1143000 }, 8458200, -1866900)} geometry="rect" spPr={{ solidFill: { hslClr: { hue: 0, lum: 50000, sat: 150000 } } }} />
  </CheckSlide>
);
