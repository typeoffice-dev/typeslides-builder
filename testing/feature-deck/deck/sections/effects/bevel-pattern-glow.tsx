// effects/bevel-pattern-glow: pattern-3d-text-effects slide 1, moved right by 32 px and down by 128 px (multiples of 32 px, so the pattern keeps its phase)
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="effects/bevel-pattern-glow"
    title="Bevel, pattern, glow"
    lookAt="a bevelled shape beside pattern, glow and plain fills"
  >
    <Shape name="Stipple" frame={moved({ x: 381000, y: 381000, width: 1619250, height: 1047750 }, 304800, 1219200)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "1F4E79" } }, prst: "pct25" } }} />
    <Shape name="Flat" frame={moved({ x: 2286000, y: 381000, width: 1619250, height: 1047750 }, 304800, 1219200)} geometry="rect" fill="#1F4E79" />
    <Shape name="Halo" frame={moved({ x: 4191000, y: 381000, width: 1619250, height: 1047750 }, 304800, 1219200)} geometry="ellipse" fill="#0F172A" spPr={{ effectLst: { glow: { rad: 152400, srgbClr: { val: "FFC000" } } } }} />
    <Shape name="Bare" frame={moved({ x: 6096000, y: 381000, width: 1619250, height: 1047750 }, 304800, 1219200)} geometry="ellipse" fill="#0F172A" />
    <Shape name="Bevelled" frame={moved({ x: 381000, y: 1809750, width: 1619250, height: 1047750 }, 304800, 1219200)} geometry="roundRect" fill="#C00000" spPr={{ scene3d: { camera: { prst: "orthographicFront" }, lightRig: { dir: "tl", rig: "threePt" } }, sp3d: { bevelT: { h: 85725, prst: "softRound", w: 114300 }, prstMaterial: "metal" } }} />
    <Shape name="Card" frame={moved({ x: 2286000, y: 1809750, width: 1619250, height: 1047750 }, 304800, 1219200)} geometry="roundRect" fill="#C00000" />
    <Shape name="Outlined" frame={moved({ x: 381000, y: 3143250, width: 3619500, height: 857250 }, 304800, 1219200)} geometry="rect" fill="#475569" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ r: [{ rPr: { b: true, lang: "en-US", ln: { solidFill: { srgbClr: { val: "0F172A" } }, w: 28575 }, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 3200 }, t: "outlined" }] }] }} />
    <Shape name="Plain" frame={moved({ x: 4191000, y: 3143250, width: 3619500, height: 857250 }, 304800, 1219200)} geometry="rect" fill="#475569" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { bIns: 76200, lIns: 76200, noAutofit: true, rIns: 76200, tIns: 76200, wrap: "square" }, lstStyle: true, p: [{ r: [{ rPr: { b: true, lang: "en-US", solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 3200 }, t: "plain" }] }] }} />
  </CheckSlide>
);
