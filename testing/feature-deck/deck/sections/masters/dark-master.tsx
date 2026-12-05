// masters/dark-master: writer-13 slide 2's text box, moved down by 125 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="masters/dark-master"
    title="A second master"
    lookAt="white title and this line from the master; the text box states no colour and draws black on the dark background"
    layout="dark-check"
  >
    <Shape frame={moved({ x: 457200, y: 274320, width: 8229600, height: 731520 }, 0, 1190625)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, sz: 2800 }, t: "The Dark Master" }] }] }} />
  </CheckSlide>
);
