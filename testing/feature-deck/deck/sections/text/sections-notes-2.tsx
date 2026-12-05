// text/sections-notes-2: writer-10 slide 4 (moved up by 32 px) and its notes, split from text/sections-notes
import { Notes, Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/sections-notes-2"
    title="A second slide with notes"
    lookAt="the slide drawn as it is with notes attached; the notes page is not compared"
  >
    <Shape frame={moved({ x: 457200, y: 1828800, width: 8229600, height: 1371600 }, 0, -304800)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, sz: 3600 }, t: "Results" }] }] }} />
    <Notes>
      <Shape placeholder={{ type: "sldImg" }} nvSpPr={{ cNvSpPr: { spLocks: { noChangeAspect: true, noGrp: true, noRot: true } } }} />
      <Shape placeholder={{ type: "body", idx: 1 }} nvSpPr={{ cNvSpPr: { spLocks: { noGrp: true } } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "The numbers, and where they came from." }] }] }} />
    </Notes>
  </CheckSlide>
);
