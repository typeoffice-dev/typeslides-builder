// text-effects/outlined-glyphs: writer-25 slide 2 without its title box, moved down by 58 px; the fixture's FAFAFA background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text-effects/outlined-glyphs"
    title="Outlined and glowing glyphs"
    lookAt="glyph outlines, glows, a highlight and letter spacing"
    background="#FAFAFA"
  >
    <Shape frame={moved({ x: 731520, y: 914400, width: 7680960, height: 914400 }, 0, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, ln: { solidFill: { srgbClr: { val: "1B2A4A" } }, w: 12700 }, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 4000 }, t: "Outlined glyphs" }] }] }} />
    <Shape frame={moved({ x: 731520, y: 2011680, width: 7680960, height: 914400 }, 0, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, effectLst: { glow: { rad: 127000, srgbClr: { alpha: [{ val: 60000 }], val: "FFC000" } } }, solidFill: { srgbClr: { val: "FFC000" } }, sz: 4000 }, t: "Glowing text" }] }] }} />
    <Shape frame={moved({ x: 731520, y: 3108960, width: 7680960, height: 914400 }, 0, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { highlight: { srgbClr: { val: "FFFF00" } }, sz: 3200 }, t: "Highlighted text" }] }] }} />
    <Shape frame={moved({ x: 731520, y: 4206240, width: 7680960, height: 914400 }, 0, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { spc: 300, sz: 3200 }, t: "Letter spaced" }] }] }} />
  </CheckSlide>
);
