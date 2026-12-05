// text/underlines-cjk: underlines slide 1, moved down by 120 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/underlines-cjk"
    title="Underline types in CJK"
    lookAt="the underline under Hangul, Japanese, Simplified and Traditional Chinese runs against the Latin one"
  >
    <Shape name="Korean" frame={moved({ x: 571500, y: 381000, width: 4953000, height: 857250 }, 0, 1143000)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "Noto Sans CJK KR" }, lang: "ko-KR", latin: { typeface: "Noto Sans CJK KR" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 3600, u: "sng" }, t: "한글 밑줄" }] }] }} />
    <Shape name="Japanese" frame={moved({ x: 571500, y: 1333500, width: 4953000, height: 857250 }, 0, 1143000)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "Noto Sans CJK KR" }, lang: "ja-JP", latin: { typeface: "Noto Sans CJK KR" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 3600, u: "sng" }, t: "かなの下線" }] }] }} />
    <Shape name="Simplified Chinese" frame={moved({ x: 571500, y: 2286000, width: 4953000, height: 857250 }, 0, 1143000)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "Noto Sans CJK KR" }, lang: "zh-CN", latin: { typeface: "Noto Sans CJK KR" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 3600, u: "sng" }, t: "简体下划线" }] }] }} />
    <Shape name="Traditional Chinese" frame={moved({ x: 571500, y: 3238500, width: 4953000, height: 857250 }, 0, 1143000)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "Noto Sans CJK KR" }, lang: "zh-TW", latin: { typeface: "Noto Sans CJK KR" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 3600, u: "sng" }, t: "繁體底線" }] }] }} />
    <Shape name="Latin" frame={moved({ x: 5715000, y: 381000, width: 3048000, height: 857250 }, 0, 1143000)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "Calibri" }, lang: "en-US", latin: { typeface: "Calibri" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 3600, u: "sng" }, t: "Latin underline" }] }] }} />
  </CheckSlide>
);
