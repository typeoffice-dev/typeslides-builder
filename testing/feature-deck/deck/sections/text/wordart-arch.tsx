// text/wordart-arch: wordart-arch slide 1, moved down by 116 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/wordart-arch"
    title="Arched WordArt"
    lookAt="textArchUp and textArchDown, centred, left and narrow, against their frames"
  >
    <Shape name="Arch up centred" frame={moved({ x: 381000, y: 381000, width: 4191000, height: 1905000 }, 0, 1104900)} geometry="rect" fill="none" line={{ width: 9525, color: "#BFBFBF" }} nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "t", bIns: 0, lIns: 0, noAutofit: true, prstTxWarp: { avLst: true, prst: "textArchUp" }, rIns: 0, tIns: 0, wrap: "none" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Calibri" }, solidFill: { srgbClr: { val: "1F3864" } }, sz: 2400 }, t: "Arch probe text" }] }] }} />
    <Shape name="Arch up left" frame={moved({ x: 4953000, y: 381000, width: 4191000, height: 1905000 }, 0, 1104900)} geometry="rect" fill="none" line={{ width: 9525, color: "#BFBFBF" }} nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "t", bIns: 0, lIns: 0, noAutofit: true, prstTxWarp: { avLst: true, prst: "textArchUp" }, rIns: 0, tIns: 0, wrap: "none" }, lstStyle: true, p: [{ pPr: { algn: "l" }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Calibri" }, solidFill: { srgbClr: { val: "1F3864" } }, sz: 2400 }, t: "Arch probe text" }] }] }} />
    <Shape name="Arch down centred" frame={moved({ x: 381000, y: 2857500, width: 4191000, height: 1905000 }, 0, 1104900)} geometry="rect" fill="none" line={{ width: 9525, color: "#BFBFBF" }} nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "t", bIns: 0, lIns: 0, noAutofit: true, prstTxWarp: { avLst: true, prst: "textArchDown" }, rIns: 0, tIns: 0, wrap: "none" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Calibri" }, solidFill: { srgbClr: { val: "1F3864" } }, sz: 2400 }, t: "Arch probe text" }] }] }} />
    <Shape name="Arch up narrow" frame={moved({ x: 4953000, y: 2857500, width: 2095500, height: 1905000 }, 0, 1104900)} geometry="rect" fill="none" line={{ width: 9525, color: "#BFBFBF" }} nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "t", bIns: 0, lIns: 0, noAutofit: true, prstTxWarp: { avLst: true, prst: "textArchUp" }, rIns: 0, tIns: 0, wrap: "none" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Calibri" }, solidFill: { srgbClr: { val: "1F3864" } }, sz: 2400 }, t: "Arch probe text" }] }] }} />
  </CheckSlide>
);
