// text/autonumber-schemes: auto-numbering slide 2, moved down by 116 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/autonumber-schemes"
    title="Number schemes"
    lookAt="numbers wider than their indent and the numbers at half-inch tab stops"
  >
    <Shape name="Large numbered list" frame={moved({ x: 381000, y: 381000, width: 4381500, height: 5048250 }, 0, 1104900)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { buAutoNum: { startAt: 9, type: "arabicPeriod" }, buFont: { typeface: "+mj-lt" }, defTabSz: 914400, indent: -180975, lvl: 0, marL: 180975 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 4000 }, t: "nine" }] }, { pPr: { buAutoNum: { startAt: 9, type: "arabicPeriod" }, buFont: { typeface: "+mj-lt" }, defTabSz: 914400, indent: -180975, lvl: 0, marL: 180975 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 4000 }, t: "ten, whose number is wider still" }] }, { pPr: { buAutoNum: { startAt: 9, type: "arabicPeriod" }, buFont: { typeface: "+mj-lt" }, defTabSz: 914400, indent: -180975, lvl: 0, marL: 180975 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 4000 }, t: "a long item that wraps onto a second line under the margin" }] }] }} />
    <Shape name="Large list with half-inch tabs" frame={moved({ x: 4953000, y: 381000, width: 4000500, height: 4381500 }, 0, 1104900)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { buAutoNum: { startAt: 1, type: "romanUcPeriod" }, defTabSz: 457200, indent: -180975, lvl: 0, marL: 180975 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 4000 }, t: "half-inch stops" }] }, { pPr: { buAutoNum: { startAt: 1, type: "romanUcPeriod" }, defTabSz: 457200, indent: -180975, lvl: 0, marL: 180975 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 4000 }, t: "still half-inch" }] }, { pPr: { buAutoNum: { startAt: 1, type: "arabicPeriod" }, indent: -180975, lvl: 0, marL: 180975 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1200 }, t: "fits its indent" }] }] }} />
  </CheckSlide>
);
