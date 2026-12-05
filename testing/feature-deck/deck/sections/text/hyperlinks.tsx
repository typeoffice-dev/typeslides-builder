// text/hyperlinks: writer-27 slide 1 buttons (moved up by 32 px) and slide 2 text (moved down by 160 px); the jump to slide 3 now lands on text/latin-break
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/hyperlinks"
    title="Linked runs and shapes"
    lookAt="the six linked buttons and the plain line below them, drawn as they are on the dark background"
    background="#0D1B2A"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 640080, y: 1828800, width: 2377440, height: 822960 }, 0, -304800)} geometry="roundRect" fill="#0077B6" nvSpPr={{ cNvPr: { hlinkClick: { rId: "https://example.com", tooltip: "The project's home" } } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1400 }, t: "Open the site" }] }] }} />
    <Shape frame={moved({ x: 3383280, y: 1828800, width: 2377440, height: 822960 }, 0, -304800)} geometry="roundRect" fill="#0096C7" nvSpPr={{ cNvPr: { hlinkClick: { action: "ppaction://hlinksldjump", rId: "slide:text/latin-break" } } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1400 }, t: "Go to slide 3" }] }] }} />
    <Shape frame={moved({ x: 6126480, y: 1828800, width: 2377440, height: 822960 }, 0, -304800)} geometry="roundRect" fill="#00B4D8" nvSpPr={{ cNvPr: { hlinkClick: { action: "ppaction://hlinkshowjump?jump=nextslide", rId: "" } } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1400 }, t: "Next slide" }] }] }} />
    <Shape frame={moved({ x: 640080, y: 3017520, width: 2377440, height: 822960 }, 0, -304800)} geometry="roundRect" fill="#48CAE4" nvSpPr={{ cNvPr: { hlinkClick: { action: "ppaction://hlinkshowjump?jump=previousslide", rId: "" } } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1400 }, t: "Previous" }] }] }} />
    <Shape frame={moved({ x: 3383280, y: 3017520, width: 2377440, height: 822960 }, 0, -304800)} geometry="roundRect" fill="#90E0EF" nvSpPr={{ cNvPr: { hlinkClick: { action: "ppaction://hlinkshowjump?jump=firstslide", rId: "" } } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1400 }, t: "First slide" }] }] }} />
    <Shape frame={moved({ x: 6126480, y: 3017520, width: 2377440, height: 822960 }, 0, -304800)} geometry="roundRect" fill="#ADE8F4" nvSpPr={{ cNvPr: { hlinkClick: { action: "ppaction://hlinkshowjump?jump=endshow", rId: "" } } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1400 }, t: "End the show" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 2286000, width: 8229600, height: 914400 }, 0, 1524000)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 3200 }, t: "The second slide" }] }] }} />
  </CheckSlide>
);
