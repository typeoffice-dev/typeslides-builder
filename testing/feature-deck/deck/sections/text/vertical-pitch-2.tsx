// text/vertical-pitch-2: vertical-pitch slide 1, its 24 pt row, moved up by 214 px; the fourth column now on the slide
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/vertical-pitch-2"
    title="Upright columns at 24 pt"
    lookAt="the column pitch of Japanese, Korean, Simplified and Traditional Chinese at 24 pt"
  >
    <Shape name="ja-JP 24 pt" frame={moved({ x: 381000, y: 3524250, width: 2476500, height: 2857500 }, 0, -2038350)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, vert: "eaVert", wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "Noto Sans CJK KR" }, lang: "ja-JP", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2400 }, t: "縦書きの確認。この段落の各行は枠の下端の余白ま" }] }] }} />
    <Shape name="ko-KR 24 pt" frame={moved({ x: 3238500, y: 3524250, width: 2476500, height: 2857500 }, 0, -2038350)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, vert: "eaVert", wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "Noto Sans CJK KR" }, lang: "ko-KR", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2400 }, t: "세로쓰기 확인. 이 문단의 각 줄은 틀의 " }] }] }} />
    <Shape name="zh-CN 24 pt" frame={moved({ x: 6096000, y: 3524250, width: 2476500, height: 2857500 }, 0, -2038350)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, vert: "eaVert", wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "Noto Sans CJK KR" }, lang: "zh-CN", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2400 }, t: "竖排检查。这一段的每一行都向下排到框的下边距为" }] }] }} />
    <Shape name="zh-TW 24 pt" frame={moved({ x: 8953500, y: 3524250, width: 2476500, height: 2857500 }, 0, -2038350)} geometry="rect" fill="#EEECE1" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, vert: "eaVert", wrap: "square" }, lstStyle: true, p: [{ pPr: true, r: [{ rPr: { ea: { typeface: "Noto Sans CJK KR" }, lang: "zh-TW", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 2400 }, t: "直排檢查。這一段的每一行都向下排到框的下邊距為" }] }] }} />
  </CheckSlide>
);
