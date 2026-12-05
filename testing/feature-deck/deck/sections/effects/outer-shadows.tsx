// effects/outer-shadows: writer-26 slide 1 without its title box, moved down by 58 px; the fixture's F0F2F5 background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="effects/outer-shadows"
    title="Outer shadows"
    lookAt="blur, distance and direction of each shadow, the inner shadow, reflection and glow"
    background="#F0F2F5"
  >
    <Shape frame={moved({ x: 457200, y: 914400, width: 2377440, height: 1463040 }, 0, 552450)} geometry="roundRect" fill="#4472C4" spPr={{ effectLst: { outerShdw: { algn: "b", blurRad: 101600, dir: 2700000, dist: 50800, rotWithShape: false, srgbClr: { alpha: [{ val: 40000 }], val: "000000" } } } }} />
    <Shape frame={moved({ x: 457200, y: 2423160, width: 2377440, height: 274320 }, 0, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "444444" } }, sz: 1000 }, t: "Soft drop" }] }] }} />
    <Shape frame={moved({ x: 3383280, y: 914400, width: 2377440, height: 1463040 }, 0, 552450)} geometry="roundRect" fill="#ED7D31" spPr={{ effectLst: { outerShdw: { algn: "b", blurRad: 25400, dir: 2700000, dist: 76200, rotWithShape: false, srgbClr: { alpha: [{ val: 60000 }], val: "000000" } } } }} />
    <Shape frame={moved({ x: 3383280, y: 2423160, width: 2377440, height: 274320 }, 0, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "444444" } }, sz: 1000 }, t: "Hard drop" }] }] }} />
    <Shape frame={moved({ x: 6309360, y: 914400, width: 2377440, height: 1463040 }, 0, 552450)} geometry="roundRect" fill="#70AD47" spPr={{ effectLst: { outerShdw: { algn: "b", blurRad: 228600, dir: 2700000, dist: 25400, rotWithShape: false, srgbClr: { alpha: [{ val: 20000 }], val: "000000" } } } }} />
    <Shape frame={moved({ x: 6309360, y: 2423160, width: 2377440, height: 274320 }, 0, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "444444" } }, sz: 1000 }, t: "Wide, faint" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3017520, width: 2377440, height: 1463040 }, 0, 552450)} geometry="roundRect" fill="#FFC000" spPr={{ effectLst: { innerShdw: { blurRad: 101600, dir: 2700000, dist: 25400, srgbClr: { alpha: [{ val: 50000 }], val: "000000" } } } }} />
    <Shape frame={moved({ x: 457200, y: 4526280, width: 2377440, height: 274320 }, 0, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "444444" } }, sz: 1000 }, t: "Inner" }] }] }} />
    <Shape frame={moved({ x: 3383280, y: 3017520, width: 2377440, height: 1463040 }, 0, 552450)} geometry="roundRect" fill="#5B9BD5" spPr={{ effectLst: { reflection: { algn: "bl", blurRad: 63500, dir: 5400000, dist: 0, endA: 0, endPos: 90000, fadeDir: 5400000, kx: 0, ky: 0, rotWithShape: false, stA: 60000, stPos: 0, sx: 100000, sy: -100000 } } }} />
    <Shape frame={moved({ x: 3383280, y: 4526280, width: 2377440, height: 274320 }, 0, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "444444" } }, sz: 1000 }, t: "Reflection" }] }] }} />
    <Shape frame={moved({ x: 6309360, y: 3017520, width: 2377440, height: 1463040 }, 0, 552450)} geometry="roundRect" fill="#9B59B6" spPr={{ effectLst: { glow: { rad: 152400, srgbClr: { alpha: [{ val: 70000 }], val: "9B59B6" } } } }} />
    <Shape frame={moved({ x: 6309360, y: 4526280, width: 2377440, height: 274320 }, 0, 552450)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "444444" } }, sz: 1000 }, t: "Glow" }] }] }} />
  </CheckSlide>
);
