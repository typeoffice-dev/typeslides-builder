// Variant kinsoku-standard: the feature deck with strictFirstAndLastChars="0", the one presentation
// attribute kinsoku-standard differs from kinsoku-strict by. Its one slide is text/kinsoku-strict's
// text box. build.py exports it with the deck's theme.ts, check.tsx and masters/ beside it.
import { Presentation, Shape } from "@typeslides/components";
import { FeatureMaster } from "./masters/feature";
import { defaultTextStyle } from "./theme";
import { CheckSlide, moved } from "./check";

export default (
  <Presentation
    slideSize={{ width: "12192000emu", height: "6858000emu" }}
    defaultTextStyle={defaultTextStyle}
    strictFirstAndLastChars={false}
  >
    <FeatureMaster />
    <CheckSlide
      id="kinsoku-standard"
      title="Kinsoku, standard"
      lookAt="the small kana allowed at the start of a line, where text/kinsoku-strict holds it off"
    >
      <Shape name="kinsoku" frame={moved({ x: 571500, y: 571500, width: 1143000, height: 2095500 }, 0, 952500)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { buNone: true, lvl: 0 }, r: [{ rPr: { ea: { typeface: "Noto Sans CJK KR" }, lang: "ja-JP", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } }, sz: 1800 }, t: "キャッシュを確認してください" }] }] }} />
    </CheckSlide>
  </Presentation>
);
