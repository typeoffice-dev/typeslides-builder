// text/vertical: vertical-text slide 1, moved down by 116 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/vertical"
    title="Vertical bodies"
    lookAt="eaVert, vert and vert270 columns, upright CJK glyphs and turned Latin ones"
  >
    <Shape name="eaVert" frame={moved({ x: 571500, y: 381000, width: 1143000, height: 4191000 }, 0, 1104900)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, vert: "eaVert", wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { altLang: "ja-JP", ea: { typeface: "Noto Sans CJK KR" }, lang: "ko-KR", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "한글 세로쓰기「日本語」、縦書き。ページー Latin 12" }] }, { pPr: true, r: [{ rPr: { altLang: "ja-JP", ea: { typeface: "Noto Sans CJK KR" }, lang: "ko-KR", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "둘째 문단。" }] }] }} />
    <Shape name="vert" frame={moved({ x: 2476500, y: 381000, width: 1143000, height: 4191000 }, 0, 1104900)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, vert: "vert", wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { altLang: "ja-JP", ea: { typeface: "Noto Sans CJK KR" }, lang: "ko-KR", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "한글 세로쓰기「日本語」、縦書き。ページー Latin 12" }] }, { pPr: true, r: [{ rPr: { altLang: "ja-JP", ea: { typeface: "Noto Sans CJK KR" }, lang: "ko-KR", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "둘째 문단。" }] }] }} />
    <Shape name="vert270" frame={moved({ x: 4381500, y: 381000, width: 1143000, height: 4191000 }, 0, 1104900)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, vert: "vert270", wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { altLang: "ja-JP", ea: { typeface: "Noto Sans CJK KR" }, lang: "ko-KR", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "한글 세로쓰기「日本語」、縦書き。ページー Latin 12" }] }, { pPr: true, r: [{ rPr: { altLang: "ja-JP", ea: { typeface: "Noto Sans CJK KR" }, lang: "ko-KR", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1600 }, t: "둘째 문단。" }] }] }} />
  </CheckSlide>
);
