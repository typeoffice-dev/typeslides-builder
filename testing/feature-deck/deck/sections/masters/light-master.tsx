// masters/light-master: writer-13 slide 1's text box (moved down by 125 px) and writer-features slide 7's text boxes (moved down by 180 px); slide 7's own heading is dropped, the deck title names the check
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="masters/light-master"
    title="Shapes from the master"
    lookAt="the dark stripe at the bottom comes from the master, the text boxes above it are the slide's own, on the master's white background"
    layout="light-check"
  >
    <Shape frame={moved({ x: 457200, y: 274320, width: 8229600, height: 731520 }, 0, 1190625)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, sz: 2800 }, t: "The Light Master" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 914400, width: 8229600, height: 2286000 }, 0, 1714500)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ choice: [{ r: { t: "The dark stripe at the bottom of every slide in this deck" } }, { br: true }, { r: { t: "is defined on the slide master. It appears on all slides" } }, { br: true }, { r: { t: "without being added individually." } }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3474720, width: 8229600, height: 1371600 }, 0, 1714500)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "555555" } }, sz: 1600 }, t: "A layout of the master's own carries the slide size the deck is set in." }] }] }} />
  </CheckSlide>
);
