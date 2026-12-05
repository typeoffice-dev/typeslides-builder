// charts/bar-legend-order: 05_charts.pptx slide 2 moved by (0, 64) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="charts/bar-legend-order"
    title="Bar chart legend order"
    lookAt="Product B listed before Product A in the legend, as the bars stack from the bottom up"
  >
    <Chart frame={moved({ x: 457200, y: 914400, width: 8229600, height: 3931920 }, 0, 609600)} spPr={{ noFill: true, ln: { noFill: true } }} chart={{ legend: { legendPos: { val: "b" } }, plotArea: { barChart: [{ axId: [{ val: 1 }, { val: 2 }], barDir: { val: "bar" }, dLbls: { delete: { val: true } }, ser: [{ cat: { strRef: { f: "Sheet1!$A$2:$A$5", strCache: { pt: [{ idx: 0, v: "Q1" }, { idx: 1, v: "Q2" }, { idx: 2, v: "Q3" }, { idx: 3, v: "Q4" }], ptCount: { val: 4 } } } }, idx: { val: 0 }, order: { val: 0 }, spPr: { ln: { solidFill: { srgbClr: { val: "4472C4" } } }, solidFill: { srgbClr: { val: "4472C4" } } }, tx: { strRef: { f: "Sheet1!$B$1", strCache: { pt: [{ idx: 0, v: "Product A" }], ptCount: { val: 1 } } } }, val: { numRef: { f: "Sheet1!$B$2:$B$5", numCache: { formatCode: "General", pt: [{ idx: 0, v: "12" }, { idx: 1, v: "19" }, { idx: 2, v: "14" }, { idx: 3, v: "22" }], ptCount: { val: 4 } } } } }, { cat: { strRef: { f: "Sheet1!$A$2:$A$5", strCache: { pt: [{ idx: 0, v: "Q1" }, { idx: 1, v: "Q2" }, { idx: 2, v: "Q3" }, { idx: 3, v: "Q4" }], ptCount: { val: 4 } } } }, idx: { val: 1 }, order: { val: 1 }, spPr: { ln: { solidFill: { srgbClr: { val: "ED7D31" } } }, solidFill: { srgbClr: { val: "ED7D31" } } }, tx: { strRef: { f: "Sheet1!$C$1", strCache: { pt: [{ idx: 0, v: "Product B" }], ptCount: { val: 1 } } } }, val: { numRef: { f: "Sheet1!$C$2:$C$5", numCache: { formatCode: "General", pt: [{ idx: 0, v: "8" }, { idx: 1, v: "15" }, { idx: 2, v: "21" }, { idx: 3, v: "17" }], ptCount: { val: 4 } } } } }] }], choice2: [{ catAx: { auto: { val: true }, axId: { val: 1 }, axPos: { val: "l" }, crossAx: { val: 2 }, lblAlgn: { val: "ctr" }, lblOffset: { val: 100 }, scaling: true } }, { valAx: { axId: { val: 2 }, axPos: { val: "b" }, crossAx: { val: 1 }, scaling: true } }], layout: true }, plotVisOnly: { val: true }, title: { overlay: { val: false }, tx: { rich: { bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Quarterly Revenue (Bar)" }] }] } } } }} lang={{ val: "en-US" }} />
  </CheckSlide>
);
