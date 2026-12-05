// text/font-chain: font-chain slide 1, moved down by 116 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/font-chain"
    title="Unregistered family"
    lookAt="runs naming a family nobody registered, drawn in the last-resort faces, and mixed runs split by face"
  >
    <Shape name="Unregistered family" frame={moved({ x: 571500, y: 381000, width: 5334000, height: 666750 }, 0, 1104900)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { lang: "en-US", latin: { typeface: "Nonesuch Display" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "chain walked to its end" }] }] }} />
    <Shape name="Registered family" frame={moved({ x: 571500, y: 1238250, width: 5334000, height: 666750 }, 0, 1104900)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "chain walked to its end" }] }] }} />
    <Shape name="Split by the run's own faces" frame={moved({ x: 571500, y: 2095500, width: 5334000, height: 666750 }, 0, 1104900)} geometry="rect" fill="#D9E2F3" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "맑은 고딕" }, lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "Latin 한글 mixed" }] }] }} />
    <Shape name="Split by the theme's faces" frame={moved({ x: 571500, y: 2952750, width: 5334000, height: 666750 }, 0, 1104900)} geometry="rect" fill="#D9E2F3" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "+mn-ea" }, lang: "en-US", latin: { typeface: "+mn-lt" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "Latin 한글 mixed" }] }] }} />
    <Shape name="No split" frame={moved({ x: 571500, y: 3810000, width: 5334000, height: 666750 }, 0, 1104900)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "Arial" }, lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "Latin 한글 mixed" }] }] }} />
  </CheckSlide>
);
