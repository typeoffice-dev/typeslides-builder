// tables/cell-bevel: cell-3d slide 1, moved by 160 px right and 94 px down
import { GraphicFrame } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="tables/cell-bevel"
    title="Cell bevel"
    lookAt="a table style's cell bevel lighting each cell, one cell stating its own bevel"
  >
    <GraphicFrame name="Bevelled table" graphic={{ graphicData: { tbl: [{ tblGrid: { gridCol: [{ w: 1905000 }, { w: 1905000 }, { w: 1905000 }] }, tblPr: { firstRow: true, lastCol: true, tableStyleId: "{66666666-7777-8888-9999-000000000000}" }, tr: [{ h: 571500, tc: [{ tcPr: true }, { tcPr: true }, { tcPr: true }] }, { h: 571500, tc: [{ tcPr: true }, { tcPr: { cell3D: { bevel: { h: 101600, prst: "angle", w: 101600 }, lightRig: { dir: "b", rig: "soft" }, prstMaterial: "softEdge" } } }, { tcPr: true }] }, { h: 571500, tc: [{ tcPr: true }, { tcPr: true }, { tcPr: true }] }] }], uri: "http://schemas.openxmlformats.org/drawingml/2006/table" } }} nvGraphicFramePr={{ cNvGraphicFramePr: true }} xfrm={{ ext: { cx: 5715000, cy: 1714500 }, off: { x: 2095500, y: 1466850 } }} />
  </CheckSlide>
);
