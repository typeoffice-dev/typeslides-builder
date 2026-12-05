// layouts/portfolio-cover: writer-34 slide 1, moved by 48, 154 px, on its master's background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="layouts/portfolio-cover"
    title="Portfolio cover"
    lookAt="the gradient band, the triangle and the card over it, and the name, rule and lines of text"
    background="#FAFAFA"
  >
    <Shape frame={moved({ x: 0, y: 0, width: 9144000, height: 2926080 }, 457200, 1466850)} geometry="rect" spPr={{ gradFill: { gsLst: { gs: [{ pos: 0, srgbClr: { val: "7209B7" } }, { pos: 100000, srgbClr: { val: "E84855" } }] }, lin: { ang: 2700000, scaled: false }, rotWithShape: true } }} />
    <Shape frame={moved({ x: 5943600, y: 2194560, width: 2926080, height: 1463040 }, 457200, 1466850)} fill="#2EC4B6" spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 6250", name: "adj" }] }, prst: "roundRect" } }} />
    <Shape frame={moved({ x: 274320, y: 1828800, width: 1371600, height: 1371600 }, 457200, 1466850)} geometry="triangle" fill="#2EC4B6" />
    <Shape frame={moved({ x: 731520, y: 731520, width: 7680960, height: 914400 }, 457200, 1466850)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 5200 }, t: "ALEX MORGAN" }] }] }} />
    <Shape frame={moved({ x: 3200400, y: 1691640, width: 2743200, height: 36576 }, 457200, 1466850)} geometry="rect" fill="#FFFFFF" />
    <Shape frame={moved({ x: 914400, y: 1828800, width: 7315200, height: 548640 }, 457200, 1466850)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 2000 }, t: "Creative Designer & Developer" }] }] }} />
    <Shape frame={moved({ x: 914400, y: 3474720, width: 7315200, height: 457200 }, 457200, 1466850)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "666680" } }, sz: 1600 }, t: "Crafting beautiful digital experiences since 2018" }] }] }} />
    <Shape frame={moved({ x: 914400, y: 4114800, width: 7315200, height: 365760 }, 457200, 1466850)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "7209B7" } }, sz: 1100 }, t: "alexmorgan.design  |  @alexmorgan  |  github.com/alexmorgan" }] }] }} />
  </CheckSlide>
);
