// layouts/pitch-columns-2: writer-30 slide 3, moved down by 116 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="layouts/pitch-columns-2"
    title="A second list of dot bullets"
    lookAt="the heading and each dot centred on its line of text"
  >
    <Shape frame={moved({ x: 457200, y: 365760, width: 8229600, height: 731520 }, 0, 1104900)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "0B1F3A" } }, sz: 3000 }, t: "The Solution" }] }] }} />
    <Shape frame={moved({ x: 640080, y: 1572768, width: 182880, height: 182880 }, 0, 1104900)} geometry="ellipse" fill="#00B4D8" />
    <Shape frame={moved({ x: 1005840, y: 1463040, width: 7498080, height: 640080 }, 0, 1104900)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "1B2A4A" } } }, t: "Routes replan themselves as the day moves." }] }] }} />
    <Shape frame={moved({ x: 640080, y: 2395728, width: 182880, height: 182880 }, 0, 1104900)} geometry="ellipse" fill="#00B4D8" />
    <Shape frame={moved({ x: 1005840, y: 2286000, width: 7498080, height: 640080 }, 0, 1104900)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "1B2A4A" } } }, t: "A delay is known before it happens." }] }] }} />
    <Shape frame={moved({ x: 640080, y: 3218688, width: 182880, height: 182880 }, 0, 1104900)} geometry="ellipse" fill="#00B4D8" />
    <Shape frame={moved({ x: 1005840, y: 3108960, width: 7498080, height: 640080 }, 0, 1104900)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "1B2A4A" } } }, t: "The cost of a decision is on the decision." }] }] }} />
  </CheckSlide>
);
