// text/sections-notes: writer-10 slides 1 to 3 (moved by -32, 112 and 256 px) and the notes of slide 1
import { Notes, Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/sections-notes"
    title="Slides with notes"
    lookAt="the slide drawn as it is with notes attached; the notes page is not compared"
  >
    <Shape frame={moved({ x: 457200, y: 1828800, width: 8229600, height: 1371600 }, 0, -304800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, sz: 3600 }, t: "Welcome" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 1828800, width: 8229600, height: 1371600 }, 0, 1066800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, sz: 3600 }, t: "The Problem" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 1828800, width: 8229600, height: 1371600 }, 0, 2438400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, sz: 3600 }, t: "The Approach" }] }] }} />
    <Notes>
      <Shape placeholder={{ type: "sldImg" }} nvSpPr={{ cNvSpPr: { spLocks: { noChangeAspect: true, noGrp: true, noRot: true } } }} />
      <Shape placeholder={{ type: "body", idx: 1 }} nvSpPr={{ cNvSpPr: { spLocks: { noGrp: true } } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Open with the agenda and the two questions." }] }] }} />
    </Notes>
  </CheckSlide>
);
