// Variant no-default-text-style: the feature deck without a default text style. PowerPoint then
// breaks a Latin word inside a text box although the master's other style states latinLnBrk 0
// (testing/powerpoint-probes/ppt-findings, latin breaks), as writer-27, -30, -31, -32 and -34 did.
// Its one slide is writer-27 slide 3's text box, unmoved, on its background.
// build.py exports it with the deck's theme.ts, check.tsx and masters/ beside it.
import { Presentation, Shape } from "@typeslides/components";
import { FeatureMaster } from "./masters/feature";
import { CheckSlide, moved } from "./check";

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }}>
    <FeatureMaster />
    <CheckSlide
      id="no-default-text-style"
      title="A text box with no default text style"
      lookAt="where the white line breaks: with no default text style a Latin word may break inside itself"
      background="#0D1B2A"
      textColor="#FFFFFF"
    >
      <Shape frame={moved({ x: 457200, y: 2286000, width: 8229600, height: 914400 }, 0, 0)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 3200 }, t: "The third slide, which the jump lands on" }] }] }} />
    </CheckSlide>
  </Presentation>
);
