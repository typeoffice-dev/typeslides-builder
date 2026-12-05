// tables/merging: writer/20_table_merging slide 1, moved by 160 px right and 10 px down
import { GraphicFrame } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="tables/merging"
    title="Merged cells"
    lookAt="a title cell merged across all four columns and a label cell merged across two rows"
  >
    <GraphicFrame graphic={{ graphicData: { tbl: [{ tblGrid: { gridCol: [{ w: 2194560 }, { w: 2011680 }, { w: 2011680 }, { w: 2011680 }] }, tr: [{ h: 548640, tc: [{ gridSpan: 4, tcPr: { anchor: "ctr", solidFill: { srgbClr: { val: "2E4057" } } }, txBody: { bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 1400 }, t: "Quarterly Results" }] }] } }, { hMerge: true, tcPr: true, txBody: { bodyPr: true, lstStyle: true, p: [true] } }, { hMerge: true, tcPr: true, txBody: { bodyPr: true, lstStyle: true, p: [true] } }, { hMerge: true, tcPr: true, txBody: { bodyPr: true, lstStyle: true, p: [true] } }] }, { h: 457200, tc: [{ rowSpan: 2, tcPr: { anchor: "ctr", solidFill: { srgbClr: { val: "DEEBF7" } } }, txBody: { bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, sz: 1400 }, t: "EMEA" }] }] } }, { tcPr: { anchor: "ctr" }, txBody: { bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { sz: 1400 }, t: "Q1" }] }] } }, { tcPr: { anchor: "ctr" }, txBody: { bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { sz: 1400 }, t: "Q2" }] }] } }, { tcPr: { anchor: "ctr" }, txBody: { bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { sz: 1400 }, t: "Q3" }] }] } }] }, { h: 457200, tc: [{ tcPr: true, txBody: { bodyPr: true, lstStyle: true, p: [true] }, vMerge: true }, { tcPr: { anchor: "ctr" }, txBody: { bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { sz: 1400 }, t: "120" }] }] } }, { tcPr: { anchor: "ctr" }, txBody: { bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { sz: 1400 }, t: "145" }] }] } }, { tcPr: { anchor: "ctr" }, txBody: { bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { sz: 1400 }, t: "161" }] }] } }] }] }], uri: "http://schemas.openxmlformats.org/drawingml/2006/table" } }} nvGraphicFramePr={{ cNvGraphicFramePr: { graphicFrameLocks: { noGrp: true } } }} xfrm={{ ext: { cx: 8229600, cy: 2286000 }, off: { x: 1981200, y: 1466850 } }} />
  </CheckSlide>
);
