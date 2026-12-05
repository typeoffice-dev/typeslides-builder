// layouts/pitch-columns: writer-30 slide 2, moved down by 116 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="layouts/pitch-columns"
    title="A list of dot bullets"
    lookAt="the heading and each dot centred on its line of text"
  >
    <Shape frame={moved({ x: 457200, y: 365760, width: 8229600, height: 731520 }, 0, 1104900)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "0B1F3A" } }, sz: 3000 }, t: "The Problem" }] }] }} />
    <Shape frame={moved({ x: 640080, y: 1572768, width: 182880, height: 182880 }, 0, 1104900)} geometry="ellipse" fill="#00B4D8" />
    <Shape frame={moved({ x: 1005840, y: 1463040, width: 7498080, height: 640080 }, 0, 1104900)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "1B2A4A" } } }, t: "A route is planned by hand, once a day." }] }] }} />
    <Shape frame={moved({ x: 640080, y: 2395728, width: 182880, height: 182880 }, 0, 1104900)} geometry="ellipse" fill="#00B4D8" />
    <Shape frame={moved({ x: 1005840, y: 2286000, width: 7498080, height: 640080 }, 0, 1104900)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "1B2A4A" } } }, t: "A late lorry is found when it arrives." }] }] }} />
    <Shape frame={moved({ x: 640080, y: 3218688, width: 182880, height: 182880 }, 0, 1104900)} geometry="ellipse" fill="#00B4D8" />
    <Shape frame={moved({ x: 1005840, y: 3108960, width: 7498080, height: 640080 }, 0, 1104900)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "1B2A4A" } } }, t: "Nobody sees the cost until the month closes." }] }] }} />
  </CheckSlide>
);
