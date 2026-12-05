// text/synthetic-bold: synthetic-bold slide 1, moved down by 100 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/synthetic-bold"
    title="Synthetic bold"
    lookAt="bold runs in a family with no bold face widened by a stroke, beside a real bold face"
  >
    <Shape name="Bold with a bold face" frame={moved({ x: 571500, y: 571500, width: 5334000, height: 1047750 }, 0, 952500)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { b: true, lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2800 }, t: "Handgloves Arial" }] }] }} />
    <Shape name="Bold with no bold face" frame={moved({ x: 571500, y: 1905000, width: 5334000, height: 1047750 }, 0, 952500)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { b: true, lang: "en-US", latin: { typeface: "Calibri" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2800 }, t: "Handgloves Calibri" }] }] }} />
    <Shape name="Not bold" frame={moved({ x: 571500, y: 3238500, width: 5334000, height: 1047750 }, 0, 952500)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2800 }, t: "Handgloves Arial" }] }] }} />
  </CheckSlide>
);
