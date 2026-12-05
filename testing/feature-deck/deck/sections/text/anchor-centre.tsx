// text/anchor-centre: text-features slide 2, moved down by 100 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/anchor-centre"
    title="Body centred across its frame"
    lookAt="the second body centred as a block (anchorCtr), its lines still left aligned"
  >
    <Shape name="Left of the frame" frame={moved({ x: 571500, y: 571500, width: 4953000, height: 1428750 }, 0, 952500)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { algn: "l" }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "anchorCtr centres" }] }, { pPr: { algn: "l" }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "the block, not the line" }] }] }} />
    <Shape name="Centred across the frame" frame={moved({ x: 571500, y: 2286000, width: 4953000, height: 1428750 }, 0, 952500)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchorCtr: true, bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { algn: "l" }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "anchorCtr centres" }] }, { pPr: { algn: "l" }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "the block, not the line" }] }] }} />
  </CheckSlide>
);
