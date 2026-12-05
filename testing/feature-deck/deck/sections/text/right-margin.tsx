// text/right-margin: right-margin slide 1, moved down by 116 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/right-margin"
    title="Paragraph right margins"
    lookAt="where each paragraph wraps with and without a right margin, left and right aligned"
  >
    <Shape name="Wraps without a right margin" frame={moved({ x: 571500, y: 381000, width: 4000500, height: 1143000 }, 0, 1104900)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { algn: "l" }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1400 }, t: "a paragraph long enough that the room it is given decides where it breaks" }] }] }} />
    <Shape name="Wraps with one" frame={moved({ x: 571500, y: 1666875, width: 4000500, height: 1143000 }, 0, 1104900)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { algn: "l", marR: 457200 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1400 }, t: "a paragraph long enough that the room it is given decides where it breaks" }] }] }} />
    <Shape name="Right-aligned without a right margin" frame={moved({ x: 571500, y: 2952750, width: 4000500, height: 1143000 }, 0, 1104900)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { algn: "r" }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1400 }, t: "a paragraph long enough that the room it is given decides where it breaks" }] }] }} />
    <Shape name="Right-aligned with one" frame={moved({ x: 571500, y: 4238625, width: 4000500, height: 1143000 }, 0, 1104900)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { algn: "r", marR: 457200 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1400 }, t: "a paragraph long enough that the room it is given decides where it breaks" }] }] }} />
  </CheckSlide>
);
