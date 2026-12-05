// layouts/education-facts: writer-32 slide 3, moved down by 140 px, on its dark background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="layouts/education-facts"
    title="Fact cards"
    lookAt="the four callout shapes, their tails and the centred text in each"
    background="#0B0C10"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 457200, y: 137160, width: 8229600, height: 365760 }, 0, 1333500)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFD700" } }, sz: 1200 }, t: "FUN FACTS" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 411480, width: 8229600, height: 514350 }, 0, 1333500)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 2600 }, t: "Amazing Things About Space" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 1097280, width: 3931920, height: 1554480 }, 0, 1333500)} geometry="wedgeRoundRectCallout" fill="#1A2744" />
    <Shape frame={moved({ x: 640080, y: 1280160, width: 3566160, height: 1097280 }, 0, 1333500)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ choice: [{ r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "Jupiter is so big that all" } }, { br: true }, { r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "other planets could fit" } }, { br: true }, { r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "inside it!" } }], pPr: { algn: "ctr" } }] }} />
    <Shape frame={moved({ x: 4754880, y: 1097280, width: 3931920, height: 1554480 }, 0, 1333500)} geometry="cloudCallout" fill="#1A2744" />
    <Shape frame={moved({ x: 4937760, y: 1280160, width: 3566160, height: 1097280 }, 0, 1333500)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ choice: [{ r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "Saturn's rings are made" } }, { br: true }, { r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "of ice and rock - some" } }, { br: true }, { r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "pieces are as big as houses!" } }], pPr: { algn: "ctr" } }] }} />
    <Shape frame={moved({ x: 457200, y: 3017520, width: 3931920, height: 1554480 }, 0, 1333500)} geometry="wedgeEllipseCallout" fill="#1A2744" />
    <Shape frame={moved({ x: 640080, y: 3200400, width: 3566160, height: 1097280 }, 0, 1333500)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ choice: [{ r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "Mars has the tallest" } }, { br: true }, { r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "volcano in the solar" } }, { br: true }, { r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "system: Olympus Mons!" } }], pPr: { algn: "ctr" } }] }} />
    <Shape frame={moved({ x: 4754880, y: 3017520, width: 3931920, height: 1554480 }, 0, 1333500)} geometry="wedgeRoundRectCallout" fill="#1A2744" />
    <Shape frame={moved({ x: 4937760, y: 3200400, width: 3566160, height: 1097280 }, 0, 1333500)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ choice: [{ r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "A day on Venus is longer" } }, { br: true }, { r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "than its year! It takes 243" } }, { br: true }, { r: { rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1300 }, t: "Earth days to rotate once." } }], pPr: { algn: "ctr" } }] }} />
  </CheckSlide>
);
