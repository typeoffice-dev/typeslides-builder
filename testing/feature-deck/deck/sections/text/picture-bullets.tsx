// text/picture-bullets: text-features slide 1, moved down by 100 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/picture-bullets"
    title="Picture bullets"
    lookAt="picture bullets beside their lines at full and half size, the 2 by 2 picture as one colour"
  >
    <Shape name="Picture bullets" frame={moved({ x: 571500, y: 571500, width: 5715000, height: 2476500 }, 0, 952500)} geometry="rect" fill="none" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ pPr: { buBlip: { blip: { rEmbed: "media/text-swatch.png" } }, indent: -266700, marL: 266700 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "bullet at the text's own size" }] }, { pPr: { buBlip: { blip: { rEmbed: "media/text-swatch.png" } }, buSzPct: { val: 50000 }, indent: -266700, marL: 266700 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "the same bullet at half the size" }] }, { pPr: { buNone: true, indent: -266700, marL: 266700 }, r: [{ rPr: { lang: "en-US", latin: { typeface: "Arial" }, solidFill: { srgbClr: { val: "1A1A1A" } } }, t: "no bullet on this line" }] }] }} />
  </CheckSlide>
);
