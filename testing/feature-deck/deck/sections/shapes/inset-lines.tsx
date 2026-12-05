// shapes/inset-lines: inset-stroke slide 1, moved by 160 px right and 124 px down
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="shapes/inset-lines"
    title="Inset lines"
    lookAt="a centred stroke (left) beside an inset one (right) on a rectangle and a rounded rectangle"
  >
    <Shape name="rect centred" frame={moved({ x: 571500, y: 381000, width: 2857500, height: 1143000 }, 1524000, 1181100)} geometry="rect" fill="#FFF2CC" spPr={{ ln: { solidFill: { srgbClr: { alpha: [{ val: 50000 }], val: "1F3864" } }, w: 114300 } }} />
    <Shape name="rect inset" frame={moved({ x: 4953000, y: 381000, width: 2857500, height: 1143000 }, 1524000, 1181100)} geometry="rect" fill="#FFF2CC" spPr={{ ln: { algn: "in", solidFill: { srgbClr: { alpha: [{ val: 50000 }], val: "1F3864" } }, w: 114300 } }} />
    <Shape name="round centred" frame={moved({ x: 571500, y: 1905000, width: 2857500, height: 1143000 }, 1524000, 1181100)} geometry="roundRect" fill="#FFF2CC" spPr={{ ln: { solidFill: { srgbClr: { alpha: [{ val: 50000 }], val: "1F3864" } }, w: 114300 } }} />
    <Shape name="round inset" frame={moved({ x: 4953000, y: 1905000, width: 2857500, height: 1143000 }, 1524000, 1181100)} geometry="roundRect" fill="#FFF2CC" spPr={{ ln: { algn: "in", solidFill: { srgbClr: { alpha: [{ val: 50000 }], val: "1F3864" } }, w: 114300 } }} />
  </CheckSlide>
);
