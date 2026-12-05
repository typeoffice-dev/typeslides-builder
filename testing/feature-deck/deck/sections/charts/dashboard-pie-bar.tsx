// charts/dashboard-pie-bar: 33_dashboard.pptx slide 2 moved by (0, 96) px
import { Shape } from "@typeslides/components";
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="charts/dashboard-pie-bar"
    title="Dashboard pie and column"
    lookAt="the pie and the green column chart side by side in their two cards"
    background="#1A1A2E"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 365760, y: 594360, width: 4114800, height: 4206240 }, 0, 914400)} fill="#16213E" spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 1778", name: "adj" }] }, prst: "roundRect" } }} />
    <Chart frame={moved({ x: 457200, y: 685800, width: 3931920, height: 4023360 }, 0, 914400)} spPr={{ noFill: true, ln: { noFill: true } }} chart={{ plotArea: { layout: true, pieChart: [{ dLbls: { delete: { val: true } }, ser: [{ cat: { strRef: { f: "Sheet1!$A$2:$A$6", strCache: { pt: [{ idx: 0, v: "Organic" }, { idx: 1, v: "Paid" }, { idx: 2, v: "Social" }, { idx: 3, v: "Referral" }, { idx: 4, v: "Direct" }], ptCount: { val: 5 } } } }, idx: { val: 0 }, order: { val: 0 }, tx: { strRef: { f: "Sheet1!$B$1", strCache: { pt: [{ idx: 0, v: "Traffic" }], ptCount: { val: 1 } } } }, val: { numRef: { f: "Sheet1!$B$2:$B$6", numCache: { formatCode: "General", pt: [{ idx: 0, v: "38" }, { idx: 1, v: "24" }, { idx: 2, v: "18" }, { idx: 3, v: "12" }, { idx: 4, v: "8" }], ptCount: { val: 5 } } } } }] }] }, plotVisOnly: { val: true }, title: { overlay: { val: false }, tx: { rich: { bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Traffic Sources" }] }] } } } }} lang={{ val: "en-US" }} />
    <Shape frame={moved({ x: 4663440, y: 594360, width: 4114800, height: 4206240 }, 0, 914400)} fill="#16213E" spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 1778", name: "adj" }] }, prst: "roundRect" } }} />
    <Chart frame={moved({ x: 4754880, y: 685800, width: 3931920, height: 4023360 }, 0, 914400)} spPr={{ noFill: true, ln: { noFill: true } }} chart={{ plotArea: { barChart: [{ axId: [{ val: 1 }, { val: 2 }], barDir: { val: "col" }, dLbls: { delete: { val: true } }, ser: [{ cat: { strRef: { f: "Sheet1!$A$2:$A$6", strCache: { pt: [{ idx: 0, v: "Organic" }, { idx: 1, v: "Paid" }, { idx: 2, v: "Social" }, { idx: 3, v: "Referral" }, { idx: 4, v: "Direct" }], ptCount: { val: 5 } } } }, idx: { val: 0 }, order: { val: 0 }, spPr: { ln: { solidFill: { srgbClr: { val: "00E676" } } }, solidFill: { srgbClr: { val: "00E676" } } }, tx: { strRef: { f: "Sheet1!$B$1", strCache: { pt: [{ idx: 0, v: "Conversion %" }], ptCount: { val: 1 } } } }, val: { numRef: { f: "Sheet1!$B$2:$B$6", numCache: { formatCode: "General", pt: [{ idx: 0, v: "4.2" }, { idx: 1, v: "3.8" }, { idx: 2, v: "2.5" }, { idx: 3, v: "5.1" }, { idx: 4, v: "6.3" }], ptCount: { val: 5 } } } } }] }], choice2: [{ catAx: { auto: { val: true }, axId: { val: 1 }, axPos: { val: "b" }, crossAx: { val: 2 }, lblAlgn: { val: "ctr" }, lblOffset: { val: 100 }, scaling: true } }, { valAx: { axId: { val: 2 }, axPos: { val: "l" }, crossAx: { val: 1 }, scaling: true } }], layout: true }, plotVisOnly: { val: true }, title: { overlay: { val: false }, tx: { rich: { bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Conversion by Channel (%)" }] }] } } } }} lang={{ val: "en-US" }} />
  </CheckSlide>
);
