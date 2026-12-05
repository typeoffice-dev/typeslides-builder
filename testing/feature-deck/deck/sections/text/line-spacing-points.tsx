// text/line-spacing-points: text-features slide 3, moved down by 100 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/line-spacing-points"
    title="Exact point line spacing"
    lookAt="the distance between baselines at percent, 36 pt and 12 pt spacing"
  >
    <Shape name="Percent spacing" frame={moved({ x: 381000, y: 571500, width: 2762250, height: 3619500 }, 0, 952500)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { lnSpc: { spcPct: { val: 100000 } } }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "first line" }] }, { pPr: { lnSpc: { spcPct: { val: 100000 } } }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "second line" }] }, { pPr: { lnSpc: { spcPct: { val: 100000 } } }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "third line" }] }] }} />
    <Shape name="36 pt spacing" frame={moved({ x: 3333750, y: 571500, width: 2762250, height: 3619500 }, 0, 952500)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { lnSpc: { spcPts: { val: 3600 } } }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "first line" }] }, { pPr: { lnSpc: { spcPts: { val: 3600 } } }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "second line" }] }, { pPr: { lnSpc: { spcPts: { val: 3600 } } }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "third line" }] }] }} />
    <Shape name="12 pt spacing" frame={moved({ x: 6286500, y: 571500, width: 2762250, height: 3619500 }, 0, 952500)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { lnSpc: { spcPts: { val: 1200 } } }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "first line" }] }, { pPr: { lnSpc: { spcPts: { val: 1200 } } }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "second line" }] }, { pPr: { lnSpc: { spcPts: { val: 1200 } } }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "third line" }] }] }} />
  </CheckSlide>
);
