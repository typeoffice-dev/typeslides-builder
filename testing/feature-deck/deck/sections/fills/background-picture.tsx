// fills/background-picture: writer-08 slide 3 in place, with its stretched picture background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="fills/background-picture"
    title="Picture background"
    lookAt="a picture stretched to the slide"
    cSld={{ bg: { bgPr: { blipFill: { blip: { rEmbed: "media/fills-backgrounds-image1.png" }, rotWithShape: true, stretch: { fillRect: true } }, effectLst: true } } }}
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 457200, y: 1828800, width: 8229600, height: 1371600 }, 0, 0)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 4000 }, t: "Image Background" }] }] }} />
  </CheckSlide>
);
