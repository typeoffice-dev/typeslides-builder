// shapes/inset-lines-2: inset-stroke slide 1, moved by 160 px right and -196 px down
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="shapes/inset-lines-2"
    title="Inset lines on dashes and picture fills"
    lookAt="a centred stroke (left) beside an inset one (right) on a dashed ellipse and on a 2 by 2 picture fill drawn as one colour"
  >
    <Shape name="ellipse dashed centred" frame={moved({ x: 571500, y: 3429000, width: 2857500, height: 1143000 }, 1524000, -1866900)} geometry="ellipse" fill="#FFF2CC" spPr={{ ln: { prstDash: { val: "dash" }, solidFill: { srgbClr: { alpha: [{ val: 50000 }], val: "1F3864" } }, w: 114300 } }} />
    <Shape name="ellipse dashed inset" frame={moved({ x: 4953000, y: 3429000, width: 2857500, height: 1143000 }, 1524000, -1866900)} geometry="ellipse" fill="#FFF2CC" spPr={{ ln: { algn: "in", prstDash: { val: "dash" }, solidFill: { srgbClr: { alpha: [{ val: 50000 }], val: "1F3864" } }, w: 114300 } }} />
    <Shape name="picture centred" frame={moved({ x: 571500, y: 4953000, width: 2857500, height: 1143000 }, 1524000, -1866900)} geometry="rect" spPr={{ blipFill: { blip: { rEmbed: "media/shapes-quadrants.png" }, stretch: { fillRect: true } }, ln: { solidFill: { srgbClr: { alpha: [{ val: 50000 }], val: "1F3864" } }, w: 114300 } }} />
    <Shape name="picture inset" frame={moved({ x: 4953000, y: 4953000, width: 2857500, height: 1143000 }, 1524000, -1866900)} geometry="rect" spPr={{ blipFill: { blip: { rEmbed: "media/shapes-quadrants.png" }, stretch: { fillRect: true } }, ln: { algn: "in", solidFill: { srgbClr: { alpha: [{ val: 50000 }], val: "1F3864" } }, w: 114300 } }} />
  </CheckSlide>
);
