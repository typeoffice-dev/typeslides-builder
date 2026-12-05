// text-effects/underline-styles: writer-25 slide 1 without its title box and rule, moved down by 49 px; the fixture's FAFAFA background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text-effects/underline-styles"
    title="Underline styles"
    lookAt="the underline styles of the writer deck"
    background="#FAFAFA"
  >
    <Shape frame={moved({ x: 731520, y: 1005840, width: 7680960, height: 548640 }, 0, 466725)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { sz: 2000, u: "sng" }, t: "Single" }] }] }} />
    <Shape frame={moved({ x: 731520, y: 1645920, width: 7680960, height: 548640 }, 0, 466725)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { sz: 2000, u: "dbl" }, t: "Double" }] }] }} />
    <Shape frame={moved({ x: 731520, y: 2286000, width: 7680960, height: 548640 }, 0, 466725)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { sz: 2000, u: "dash" }, t: "Dash" }] }] }} />
    <Shape frame={moved({ x: 731520, y: 2926080, width: 7680960, height: 548640 }, 0, 466725)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { sz: 2000, u: "dotted" }, t: "Dotted" }] }] }} />
    <Shape frame={moved({ x: 731520, y: 3566160, width: 7680960, height: 548640 }, 0, 466725)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { sz: 2000, u: "wavy" }, t: "Wavy" }] }] }} />
    <Shape frame={moved({ x: 731520, y: 4206240, width: 7680960, height: 548640 }, 0, 466725)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ r: [{ rPr: { sz: 2000, u: "heavy" }, t: "Heavy" }] }] }} />
  </CheckSlide>
);
