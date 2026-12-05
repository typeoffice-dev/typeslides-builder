// fills/patterns: writer-16 slide 1 without its title box, moved down by 96 px (a multiple of 32 px, so the patterns keep their phase); the fixture's 1A1A2E background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="fills/patterns"
    title="Pattern fills"
    lookAt="each preset pattern's cells"
    background="#1A1A2E"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 365760, y: 777240, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "4472C4" } }, prst: "cross" } }} />
    <Shape frame={moved({ x: 365760, y: 1809750, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "Cross" }] }] }} />
    <Shape frame={moved({ x: 2503170, y: 777240, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "ED7D31" } }, prst: "dnDiag" } }} />
    <Shape frame={moved({ x: 2503170, y: 1809750, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "DnDiag" }] }] }} />
    <Shape frame={moved({ x: 4640580, y: 777240, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "70AD47" } }, prst: "horz" } }} />
    <Shape frame={moved({ x: 4640580, y: 1809750, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "Horz" }] }] }} />
    <Shape frame={moved({ x: 6777990, y: 777240, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "FFC000" } }, prst: "vert" } }} />
    <Shape frame={moved({ x: 6777990, y: 1809750, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "Vert" }] }] }} />
    <Shape frame={moved({ x: 365760, y: 2194560, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "5B9BD5" } }, prst: "dotDmnd" } }} />
    <Shape frame={moved({ x: 365760, y: 3227070, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "DotDmnd" }] }] }} />
    <Shape frame={moved({ x: 2503170, y: 2194560, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "FF6384" } }, prst: "lgCheck" } }} />
    <Shape frame={moved({ x: 2503170, y: 3227070, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "LgCheck" }] }] }} />
    <Shape frame={moved({ x: 4640580, y: 2194560, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "36A2EB" } }, prst: "smCheck" } }} />
    <Shape frame={moved({ x: 4640580, y: 3227070, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "SmCheck" }] }] }} />
    <Shape frame={moved({ x: 6777990, y: 2194560, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "9966FF" } }, prst: "horzBrick" } }} />
    <Shape frame={moved({ x: 6777990, y: 3227070, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "HorzBrick" }] }] }} />
    <Shape frame={moved({ x: 365760, y: 3611880, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "FF9F40" } }, prst: "wave" } }} />
    <Shape frame={moved({ x: 365760, y: 4644390, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "Wave" }] }] }} />
    <Shape frame={moved({ x: 2503170, y: 3611880, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "4BC0C0" } }, prst: "zigZag" } }} />
    <Shape frame={moved({ x: 2503170, y: 4644390, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "ZigZag" }] }] }} />
    <Shape frame={moved({ x: 4640580, y: 3611880, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "C9CBCF" } }, prst: "trellis" } }} />
    <Shape frame={moved({ x: 4640580, y: 4644390, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "Trellis" }] }] }} />
    <Shape frame={moved({ x: 6777990, y: 3611880, width: 2000250, height: 1051560 }, 0, 914400)} geometry="rect" spPr={{ pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "E74C3C" } }, prst: "sphere" } }} />
    <Shape frame={moved({ x: 6777990, y: 4644390, width: 2000250, height: 266700 }, 0, 914400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1000 }, t: "Sphere" }] }] }} />
  </CheckSlide>
);
