// effects/soft-edges-shapes: soft-edges slide 1, moved right by 8 px and down by 114 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="effects/soft-edges-shapes"
    title="Soft edges"
    lookAt="soft edges on shapes"
  >
    <Shape name="Soft 1" frame={moved({ x: 381000, y: 381000, width: 3619500, height: 1905000 }, 76200, 1085850)} geometry="rect" fill="#4472C4" line="none" spPr={{ effectLst: { softEdge: { rad: 63500 } } }} />
    <Shape name="Soft 2" frame={moved({ x: 4762500, y: 381000, width: 3619500, height: 1905000 }, 76200, 1085850)} geometry="rect" fill="#4472C4" line="none" spPr={{ effectLst: { softEdge: { rad: 254000 } } }} />
    <Shape name="Soft 3" frame={moved({ x: 381000, y: 2762250, width: 3619500, height: 1905000 }, 76200, 1085850)} geometry="ellipse" fill="#4472C4" line="none" spPr={{ effectLst: { softEdge: { rad: 127000 } } }} />
  </CheckSlide>
);
