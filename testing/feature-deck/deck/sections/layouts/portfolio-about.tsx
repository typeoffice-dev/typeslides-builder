// layouts/portfolio-about: writer-34 slide 2, moved down by 135 px, on its master's background
import { Picture, Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="layouts/portfolio-about"
    title="Picture beside a paragraph"
    lookAt="the picture and the wrapped paragraph beside it, under the kicker and heading"
    background="#FAFAFA"
  >
    <Shape frame={moved({ x: 457200, y: 182880, width: 8229600, height: 365760 }, 0, 1285875)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "E84855" } }, sz: 1200 }, t: "ABOUT ME" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 457200, width: 8229600, height: 514350 }, 0, 1285875)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "1A1A2E" } }, sz: 2600 }, t: "Designer, Developer, Problem Solver" }] }] }} />
    <Picture frame={moved({ x: 457200, y: 1097280, width: 3749040, height: 3291840 }, 0, 1285875)} geometry="rect" blipFill={{ blip: { rEmbed: "media/layouts-creative-portfolio-image1.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: { picLocks: { noChangeAspect: true } }, cNvPr: { descr: "A portrait" } }} />
    <Shape frame={moved({ x: 4572000, y: 1097280, width: 4114800, height: 3291840 }, 0, 1285875)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "666680" } }, sz: 1300 }, t: "I design and build digital products that people enjoy using. Eight years across brand, interface and front-end work, most of it with small teams shipping to real deadlines. I care about the bit between the idea and the thing that ships." }] }] }} />
  </CheckSlide>
);
