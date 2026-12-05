// text/kinsoku-strict: kinsoku-strict slide 1, moved down by 100 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/kinsoku-strict"
    title="Kinsoku, strict"
    lookAt="the small kana held off the start of a line"
  >
    <Shape name="kinsoku" frame={moved({ x: 571500, y: 571500, width: 1143000, height: 2095500 }, 0, 952500)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { buNone: true, lvl: 0 }, r: [{ rPr: { ea: { typeface: "Noto Sans CJK KR" }, lang: "ja-JP", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "キャッシュを確認してください" }] }] }} />
  </CheckSlide>
);
