// text/grid: writer-09 without its title, moved down by 48 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/grid"
    title="A grid of text boxes"
    lookAt="each cell's fill, corners and centred text"
  >
    <Shape frame={moved({ x: 457200, y: 1097280, width: 2621280, height: 1828800 }, 0, 457200)} geometry="roundRect" fill="#4472C4" />
    <Shape frame={moved({ x: 457200, y: 1097280, width: 2621280, height: 1828800 }, 0, 457200)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "Cell 1" }] }] }} />
    <Shape frame={moved({ x: 3261360, y: 1097280, width: 2621280, height: 1828800 }, 0, 457200)} geometry="roundRect" fill="#ED7D31" />
    <Shape frame={moved({ x: 3261360, y: 1097280, width: 2621280, height: 1828800 }, 0, 457200)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "Cell 2" }] }] }} />
    <Shape frame={moved({ x: 6065520, y: 1097280, width: 2621280, height: 1828800 }, 0, 457200)} geometry="roundRect" fill="#70AD47" />
    <Shape frame={moved({ x: 6065520, y: 1097280, width: 2621280, height: 1828800 }, 0, 457200)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "Cell 3" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3108960, width: 2621280, height: 1828800 }, 0, 457200)} geometry="roundRect" fill="#FFC000" />
    <Shape frame={moved({ x: 457200, y: 3108960, width: 2621280, height: 1828800 }, 0, 457200)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "Cell 4" }] }] }} />
    <Shape frame={moved({ x: 3261360, y: 3108960, width: 2621280, height: 1828800 }, 0, 457200)} geometry="roundRect" fill="#5B9BD5" />
    <Shape frame={moved({ x: 3261360, y: 3108960, width: 2621280, height: 1828800 }, 0, 457200)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "Cell 5" }] }] }} />
    <Shape frame={moved({ x: 6065520, y: 3108960, width: 2621280, height: 1828800 }, 0, 457200)} geometry="roundRect" fill="#A9D18E" />
    <Shape frame={moved({ x: 6065520, y: 3108960, width: 2621280, height: 1828800 }, 0, 457200)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "Cell 6" }] }] }} />
  </CheckSlide>
);
