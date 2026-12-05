// shapes/custom-geometry: writer/19_custom_geometry slide 1, moved by 160 px right and 39 px down
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="shapes/custom-geometry"
    title="Custom geometry"
    lookAt="a star, an arrow and a chevron drawn from custom paths on a grey background"
    background="#F0F0F0"
  >
    <Shape frame={moved({ x: 731520, y: 1097280, width: 2194560, height: 2194560 }, 1524000, 371475)} fill="#FFC000" spPr={{ custGeom: { ahLst: true, avLst: true, cxnLst: true, gdLst: true, pathLst: { path: [{ choice: [{ moveTo: { pt: { x: 50, y: 0 } } }, { lnTo: { pt: { x: 59, y: 35 } } }, { lnTo: { pt: { x: 98, y: 35 } } }, { lnTo: { pt: { x: 65, y: 57 } } }, { lnTo: { pt: { x: 79, y: 91 } } }, { lnTo: { pt: { x: 50, y: 70 } } }, { lnTo: { pt: { x: 21, y: 91 } } }, { lnTo: { pt: { x: 35, y: 57 } } }, { lnTo: { pt: { x: 2, y: 35 } } }, { lnTo: { pt: { x: 41, y: 35 } } }, { close: true }], h: 100, w: 100 }] }, rect: { b: "b", l: "l", r: "r", t: "t" } } }} />
    <Shape frame={moved({ x: 3474720, y: 1371600, width: 2194560, height: 1645920 }, 1524000, 371475)} fill="#4472C4" spPr={{ custGeom: { ahLst: true, avLst: true, cxnLst: true, gdLst: true, pathLst: { path: [{ choice: [{ moveTo: { pt: { x: 0, y: 3 } } }, { lnTo: { pt: { x: 6, y: 3 } } }, { lnTo: { pt: { x: 6, y: 0 } } }, { lnTo: { pt: { x: 10, y: 5 } } }, { lnTo: { pt: { x: 6, y: 10 } } }, { lnTo: { pt: { x: 6, y: 7 } } }, { lnTo: { pt: { x: 0, y: 7 } } }, { close: true }], h: 10, w: 10 }] }, rect: { b: "b", l: "l", r: "r", t: "t" } } }} />
    <Shape frame={moved({ x: 6217920, y: 1371600, width: 2194560, height: 1645920 }, 1524000, 371475)} fill="#70AD47" spPr={{ custGeom: { ahLst: true, avLst: true, cxnLst: true, gdLst: true, pathLst: { path: [{ choice: [{ moveTo: { pt: { x: 0, y: 0 } } }, { lnTo: { pt: { x: 7, y: 0 } } }, { lnTo: { pt: { x: 10, y: 5 } } }, { lnTo: { pt: { x: 7, y: 10 } } }, { lnTo: { pt: { x: 0, y: 10 } } }, { lnTo: { pt: { x: 3, y: 5 } } }, { close: true }], h: 10, w: 10 }] }, rect: { b: "b", l: "l", r: "r", t: "t" } } }} />
  </CheckSlide>
);
