// text/scripts (new coverage): one sentence in each script the deck measures, at three sizes, so each
// CJK script is drawn beside Latin on one slide.
import { P, R, TextBox } from "@typeslides/components";
import { CheckSlide } from "../../check";

const SCRIPTS = [
  { lang: "en-US", text: "Glyphs set side by side" },
  { lang: "ko-KR", text: "글자를 나란히 놓습니다" },
  { lang: "zh-CN", text: "文字并排排列" },
  { lang: "zh-TW", text: "文字並排排列" },
  { lang: "ja-JP", text: "文字を並べて置きます" },
];
const FONT = { latin: "Calibri", ea: "Noto Sans CJK KR" };
const COLUMNS = [
  { size: "12pt", x: "0.5in", width: "3in" },
  { size: "18pt", x: "3.625in", width: "3.875in" },
  { size: "28pt", x: "7.625in", width: "5.208in" },
] as const;

export default (
  <CheckSlide
    id="text/scripts"
    title="Scripts set side by side"
    lookAt="each script's baseline, size and line height against the others"
  >
    {COLUMNS.map((column) => (
      <TextBox
        key={`scripts-${column.size}`}
        name={`Scripts ${column.size}`}
        frame={{ x: column.x, y: "1.625in", width: column.width, height: "3.5in" }}
      >
        {SCRIPTS.map((script) => (
          <P key={script.lang}>
            <R lang={script.lang} font={FONT} size={column.size}>
              {script.text}
            </R>
          </P>
        ))}
      </TextBox>
    ))}
    <TextBox key="scripts-mixed" name="Scripts on one line" frame={{ x: "0.5in", y: "5.5in", width: "12.333in", height: "0.75in" }}>
      <R lang="en-US" font={FONT} size="24pt">Latin </R>
      <R lang="ko-KR" font={FONT} size="24pt">한국어 </R>
      <R lang="zh-CN" font={FONT} size="24pt">简体中文 </R>
      <R lang="zh-TW" font={FONT} size="24pt">繁體中文 </R>
      <R lang="ja-JP" font={FONT} size="24pt">日本語のかな</R>
    </TextBox>
  </CheckSlide>
);
