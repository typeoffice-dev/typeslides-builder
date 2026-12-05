// pictures/geometry: picture-geometry slide 1, moved by 160 px right and 114 px down
import { Picture } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="pictures/geometry"
    title="Pictures cut to outlines"
    lookAt="preset and custom outlines, turned, shadowed and cropped; the last picture states no geometry and is not drawn"
  >
    <Picture name="rect" frame={moved({ x: 381000, y: 381000, width: 1905000, height: 1143000 }, 1524000, 1085850)} geometry="rect" blipFill={{ blip: { rEmbed: "media/pictures-quadrants.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="round default" frame={moved({ x: 2667000, y: 381000, width: 1905000, height: 1143000 }, 1524000, 1085850)} geometry="roundRect" blipFill={{ blip: { rEmbed: "media/pictures-quadrants.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="pill" frame={moved({ x: 4953000, y: 381000, width: 1905000, height: 1143000 }, 1524000, 1085850)} blipFill={{ blip: { rEmbed: "media/pictures-quadrants.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 50000", name: "adj" }] }, prst: "roundRect" } }} />
    <Picture name="circle" frame={moved({ x: 7239000, y: 381000, width: 1333500, height: 1333500 }, 1524000, 1085850)} geometry="ellipse" blipFill={{ blip: { rEmbed: "media/pictures-quadrants.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="oval" frame={moved({ x: 381000, y: 2286000, width: 1905000, height: 1143000 }, 1524000, 1085850)} geometry="ellipse" blipFill={{ blip: { rEmbed: "media/pictures-quadrants.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="round turned flipped" frame={moved({ x: 2667000, y: 2286000, width: 1905000, height: 1143000, rotation: 1800000, flipH: true }, 1524000, 1085850)} blipFill={{ blip: { rEmbed: "media/pictures-quadrants.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 30000", name: "adj" }] }, prst: "roundRect" } }} />
    <Picture name="round shadowed" frame={moved({ x: 4953000, y: 2286000, width: 1905000, height: 1143000 }, 1524000, 1085850)} blipFill={{ blip: { rEmbed: "media/pictures-quadrants.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} spPr={{ effectLst: { outerShdw: { algn: "tl", blurRad: 76200, dir: 2700000, dist: 76200, rotWithShape: false, srgbClr: { alpha: [{ val: 60000 }], val: "000000" } } }, prstGeom: { avLst: { gd: [{ fmla: "val 25000", name: "adj" }] }, prst: "roundRect" } }} />
    <Picture name="triangle" frame={moved({ x: 7239000, y: 2286000, width: 1333500, height: 1333500 }, 1524000, 1085850)} blipFill={{ blip: { rEmbed: "media/pictures-quadrants.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} spPr={{ custGeom: { ahLst: true, avLst: true, cxnLst: true, gdLst: true, pathLst: { path: [{ choice: [{ moveTo: { pt: { x: 500, y: 0 } } }, { lnTo: { pt: { x: 1000, y: 1000 } } }, { lnTo: { pt: { x: 0, y: 1000 } } }, { close: true }], h: 1000, w: 1000 }] }, rect: { b: "b", l: "l", r: "r", t: "t" } } }} />
    <Picture name="round cropped" frame={moved({ x: 381000, y: 4191000, width: 1905000, height: 1143000 }, 1524000, 1085850)} blipFill={{ blip: { rEmbed: "media/pictures-quadrants.png" }, srcRect: { l: 25000, t: 25000 }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 40000", name: "adj" }] }, prst: "roundRect" } }} />
    <Picture name="no geometry" frame={moved({ x: 2667000, y: 4191000, width: 1905000, height: 1143000 }, 1524000, 1085850)} blipFill={{ blip: { rEmbed: "media/pictures-quadrants.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
  </CheckSlide>
);
