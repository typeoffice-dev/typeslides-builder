// fills/background-picture-2: writer-features slide 6 in place, with its picture background (no stretch, no tile)
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="fills/background-picture-2"
    title="Picture background without stretch"
    lookAt="a picture background whose fill states neither stretch nor tile"
    cSld={{ bg: { bgPr: { blipFill: { blip: { rEmbed: "media/fills-features-image1.png" }, rotWithShape: true }, effectLst: true } } }}
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 457200, y: 2286000, width: 8229600, height: 1097280 }, 0, 0)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 4000 }, t: "Background Image" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3474720, width: 8229600, height: 731520 }, 0, 0)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1600 }, t: "The slide background is a picture, stretched to the slide." }] }] }} />
  </CheckSlide>
);
