// effects/soft-edges-mixed: soft-edges slide 3, moved right by 8 px and down by 114 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="effects/soft-edges-mixed"
    title="Soft edges on several kinds"
    lookAt="soft edges with other effects"
  >
    <Shape name="Soft 1" frame={moved({ x: 381000, y: 381000, width: 3619500, height: 1905000 }, 76200, 1085850)} geometry="rect" fill="#4472C4" line="none" spPr={{ effectLst: { innerShdw: { blurRad: 101600, dir: 2700000, dist: 76200, srgbClr: { val: "000000" } }, softEdge: { rad: 63500 } } }} />
    <Shape name="Soft 2" frame={moved({ x: 4762500, y: 381000, width: 3619500, height: 1905000 }, 76200, 1085850)} geometry="rect" fill="#4472C4" line="none" spPr={{ effectLst: { innerShdw: { blurRad: 101600, dir: 2700000, dist: 76200, srgbClr: { val: "000000" } }, softEdge: { rad: 254000 } } }} />
    <Shape name="Soft 3" frame={moved({ x: 381000, y: 2762250, width: 3619500, height: 1905000 }, 76200, 1085850)} geometry="ellipse" fill="#4472C4" line="none" spPr={{ effectLst: { innerShdw: { blurRad: 101600, dir: 2700000, dist: 76200, srgbClr: { val: "000000" } }, softEdge: { rad: 127000 } } }} />
    <Shape name="Soft 4" frame={moved({ x: 4762500, y: 2762250, width: 3619500, height: 1905000 }, 76200, 1085850)} geometry="rect" fill="#4472C4" line="none" spPr={{ effectLst: { innerShdw: { blurRad: 101600, dir: 2700000, dist: 76200, srgbClr: { val: "000000" } } } }} />
  </CheckSlide>
);
