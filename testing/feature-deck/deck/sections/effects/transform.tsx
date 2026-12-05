// effects/transform: transform-effect slide 1, moved right by 8 px and down by 94 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="effects/transform"
    title="Transform effects"
    lookAt="skew and scale of each axis, the words drawn again in place"
  >
    <Shape name="plain" frame={moved({ x: 381000, y: 571500, width: 1905000, height: 952500 }, 76200, 895350)} geometry="rect" fill="#4472C4" line={{ width: 28575, color: "#1F3864" }} nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "plain" }] }] }} />
    <Shape name="scale" frame={moved({ x: 3238500, y: 571500, width: 1905000, height: 952500 }, 76200, 895350)} geometry="rect" fill="#4472C4" line={{ width: 28575, color: "#1F3864" }} nvSpPr={{ cNvSpPr: { txBox: true } }} spPr={{ effectDag: { type: "tree", xfrm: [{ sx: 80000, sy: 60000 }] } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "scale" }] }] }} />
    <Shape name="skew" frame={moved({ x: 6096000, y: 571500, width: 1905000, height: 952500 }, 76200, 895350)} geometry="rect" fill="#4472C4" line={{ width: 28575, color: "#1F3864" }} nvSpPr={{ cNvSpPr: { txBox: true } }} spPr={{ effectDag: { type: "tree", xfrm: [{ kx: 1200000 }] } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "skew" }] }] }} />
    <Shape name="offset" frame={moved({ x: 381000, y: 2476500, width: 1905000, height: 952500 }, 76200, 895350)} geometry="rect" fill="#4472C4" line={{ width: 28575, color: "#1F3864" }} nvSpPr={{ cNvSpPr: { txBox: true } }} spPr={{ effectDag: { type: "tree", xfrm: [{ tx: 285750, ty: 190500 }] } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "offset" }] }] }} />
    <Shape name="all three" frame={moved({ x: 3238500, y: 2476500, width: 1905000, height: 952500 }, 76200, 895350)} geometry="rect" fill="#4472C4" line={{ width: 28575, color: "#1F3864" }} nvSpPr={{ cNvSpPr: { txBox: true } }} spPr={{ effectDag: { type: "tree", xfrm: [{ kx: 1200000, ky: -600000, sx: 80000, sy: 60000, tx: 285750, ty: 190500 }] } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "all three" }] }] }} />
  </CheckSlide>
);
