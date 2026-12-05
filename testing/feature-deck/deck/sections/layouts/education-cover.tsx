// layouts/education-cover: writer-32 slide 1, moved by 96, 126 px, on its dark background
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="layouts/education-cover"
    title="Cover with decorations"
    lookAt="the sun, the planets in a row, the stars and the title and subtitle beside them"
    background="#0B0C10"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: -457200, y: 1371600, width: 2286000, height: 2286000 }, 914400, 1200150)} geometry="ellipse" fill="#FFD700" />
    <Shape frame={moved({ x: 1828800, y: 1097280, width: 6858000, height: 1097280 }, 914400, 1200150)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 4400 }, t: "THE SOLAR SYSTEM" }] }] }} />
    <Shape frame={moved({ x: 1828800, y: 2286000, width: 6858000, height: 548640 }, 914400, 1200150)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { solidFill: { srgbClr: { val: "8892A0" } } }, t: "A Journey Through Our Cosmic Neighborhood" }] }] }} />
    <Shape frame={moved({ x: 1097280, y: 3657600, width: 182880, height: 182880 }, 914400, 1200150)} geometry="ellipse" fill="#B0B0B0" />
    <Shape frame={moved({ x: 2011680, y: 3611880, width: 274320, height: 274320 }, 914400, 1200150)} geometry="ellipse" fill="#E8A84C" />
    <Shape frame={moved({ x: 3017520, y: 3602736, width: 292608, height: 292608 }, 914400, 1200150)} geometry="ellipse" fill="#4488CC" />
    <Shape frame={moved({ x: 4041648, y: 3634740, width: 228600, height: 228600 }, 914400, 1200150)} geometry="ellipse" fill="#CC4422" />
    <Shape frame={moved({ x: 5001768, y: 3474720, width: 548640, height: 548640 }, 914400, 1200150)} geometry="ellipse" fill="#D4A574" />
    <Shape frame={moved({ x: 6281928, y: 3520440, width: 457200, height: 457200 }, 914400, 1200150)} geometry="ellipse" fill="#C4A35A" />
    <Shape frame={moved({ x: 7470648, y: 3566160, width: 365760, height: 365760 }, 914400, 1200150)} geometry="ellipse" fill="#7BC8C8" />
    <Shape frame={moved({ x: 8567928, y: 3575304, width: 347472, height: 347472 }, 914400, 1200150)} geometry="ellipse" fill="#4466AA" />
    <Shape frame={moved({ x: 2926080, y: 731520, width: 54864, height: 54864 }, 914400, 1200150)} geometry="ellipse" fill="#FFFFFF" />
    <Shape frame={moved({ x: 6858000, y: 457200, width: 36576, height: 36576 }, 914400, 1200150)} geometry="ellipse" fill="#FFFFFF" />
    <Shape frame={moved({ x: 8046720, y: 1371600, width: 45720, height: 45720 }, 914400, 1200150)} geometry="ellipse" fill="#FFFFFF" />
    <Shape frame={moved({ x: 4572000, y: 274320, width: 27432, height: 27432 }, 914400, 1200150)} geometry="ellipse" fill="#FFFFFF" />
    <Shape frame={moved({ x: 8412480, y: 2926080, width: 36576, height: 36576 }, 914400, 1200150)} geometry="ellipse" fill="#FFFFFF" />
    <Shape frame={moved({ x: 1371600, y: 365760, width: 45720, height: 45720 }, 914400, 1200150)} geometry="ellipse" fill="#FFFFFF" />
    <Shape frame={moved({ x: 6217920, y: 4389120, width: 36576, height: 36576 }, 914400, 1200150)} geometry="ellipse" fill="#FFFFFF" />
  </CheckSlide>
);
