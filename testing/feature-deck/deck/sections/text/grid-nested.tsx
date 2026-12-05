// text/grid-nested: writer-14 without its title, moved down by 64 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/grid-nested"
    title="Nested grids of text boxes"
    lookAt="each track's fill, corners and centred text under the banner"
  >
    <Shape frame={moved({ x: 457200, y: 914400, width: 8229600, height: 457200 }, 0, 609600)} geometry="rect" fill="#2E4057" />
    <Shape frame={moved({ x: 457200, y: 914400, width: 8229600, height: 457200 }, 0, 609600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1400 }, t: "One wide track, three narrow" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 1645920, width: 3657600, height: 2926080 }, 0, 609600)} geometry="roundRect" fill="#4472C4" />
    <Shape frame={moved({ x: 457200, y: 1645920, width: 3657600, height: 2926080 }, 0, 609600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1600 }, t: "Track 1" }] }] }} />
    <Shape frame={moved({ x: 4251960, y: 1645920, width: 1386840, height: 2926080 }, 0, 609600)} geometry="roundRect" fill="#ED7D31" />
    <Shape frame={moved({ x: 4251960, y: 1645920, width: 1386840, height: 2926080 }, 0, 609600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1600 }, t: "Track 2" }] }] }} />
    <Shape frame={moved({ x: 5775960, y: 1645920, width: 1386840, height: 2926080 }, 0, 609600)} geometry="roundRect" fill="#70AD47" />
    <Shape frame={moved({ x: 5775960, y: 1645920, width: 1386840, height: 2926080 }, 0, 609600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1600 }, t: "Track 3" }] }] }} />
    <Shape frame={moved({ x: 7299960, y: 1645920, width: 1386840, height: 2926080 }, 0, 609600)} geometry="roundRect" fill="#FFC000" />
    <Shape frame={moved({ x: 7299960, y: 1645920, width: 1386840, height: 2926080 }, 0, 609600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1600 }, t: "Track 4" }] }] }} />
  </CheckSlide>
);
