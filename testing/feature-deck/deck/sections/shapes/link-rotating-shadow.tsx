// shapes/link-rotating-shadow: writer/features slide 4, moved by 160 px right and 58 px down
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="shapes/link-rotating-shadow"
    title="Linked shape, rotating shadow"
    lookAt="a web link and a slide jump on two buttons; the blue rectangle's shadow turns with it, the green one's does not"
  >
    <Shape frame={moved({ x: 457200, y: 914400, width: 3657600, height: 914400 }, 1524000, 552450)} fill="#4472C4" nvSpPr={{ cNvPr: { hlinkClick: { rId: "https://github.com/rebo/deckmint", tooltip: "Open the project" } } }} spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 8000", name: "adj" }] }, prst: "roundRect" } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1400 }, t: "Open the project" }] }] }} />
    <Shape frame={moved({ x: 5029200, y: 914400, width: 3657600, height: 914400 }, 1524000, 552450)} fill="#ED7D31" nvSpPr={{ cNvPr: { hlinkClick: { action: "ppaction://hlinksldjump", rId: "slide:text/scripts" } } }} spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 8000", name: "adj" }] }, prst: "roundRect" } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1400 }, t: "Jump to slide 1" }] }] }} />
    <Shape frame={moved({ x: 1371600, y: 2377440, width: 2743200, height: 1463040, rotation: 1800000 }, 1524000, 552450)} geometry="rect" fill="#4472C4" spPr={{ effectLst: { outerShdw: { algn: "b", blurRad: 76200, dir: 2700000, dist: 76200, rotWithShape: true, srgbClr: { alpha: [{ val: 50000 }], val: "000000" } } } }} />
    <Shape frame={moved({ x: 5029200, y: 2377440, width: 2743200, height: 1463040, rotation: 1800000 }, 1524000, 552450)} geometry="rect" fill="#70AD47" spPr={{ effectLst: { outerShdw: { algn: "b", blurRad: 76200, dir: 2700000, dist: 76200, rotWithShape: false, srgbClr: { alpha: [{ val: 50000 }], val: "000000" } } } }} />
  </CheckSlide>
);
