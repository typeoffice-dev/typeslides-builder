// charts/clustered-column-b: chart-grouping.pptx slide 6 moved by (0, 64) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="charts/clustered-column-b"
    title="Clustered columns: colours varied by point"
    lookAt="one series whose four columns each take the next accent colour, and the legend naming the quarters"
  >
    <Chart frame={moved({ x: 457200, y: 914400, width: 8229600, height: 3657600 }, 0, 609600)} spPr={{ noFill: true, ln: { noFill: true } }} chart={{ legend: { legendPos: { val: "b" } }, plotArea: { barChart: [{ axId: [{ val: 1 }, { val: 2 }], barDir: { val: "col" }, dLbls: { delete: { val: true } }, grouping: { val: "clustered" }, ser: [{ cat: { strRef: { f: "Sheet1!$A$2:$A$5", strCache: { pt: [{ idx: 0, v: "Q1" }, { idx: 1, v: "Q2" }, { idx: 2, v: "Q3" }, { idx: 3, v: "Q4" }], ptCount: { val: 4 } } } }, idx: { val: 0 }, order: { val: 0 }, tx: { strRef: { f: "Sheet1!$B$1", strCache: { pt: [{ idx: 0, v: "North" }], ptCount: { val: 1 } } } }, val: { numRef: { f: "Sheet1!$B$2:$B$5", numCache: { formatCode: "General", pt: [{ idx: 0, v: "18" }, { idx: 1, v: "24" }, { idx: 2, v: "21" }, { idx: 3, v: "30" }], ptCount: { val: 4 } } } } }], varyColors: { val: true } }], choice2: [{ catAx: { auto: { val: true }, axId: { val: 1 }, axPos: { val: "b" }, crossAx: { val: 2 }, lblAlgn: { val: "ctr" }, lblOffset: { val: 100 }, majorTickMark: { val: "out" }, scaling: true, title: { overlay: { val: false }, tx: { rich: { bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Quarter" }] }] } } } } }, { valAx: { axId: { val: 2 }, axPos: { val: "l" }, crossAx: { val: 1 }, majorGridlines: true, majorTickMark: { val: "out" }, scaling: true, title: { overlay: { val: false }, tx: { rich: { bodyPr: { rot: -5400000, vert: "horz" }, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Sales" }] }] } } } } }], layout: true }, plotVisOnly: { val: true } }} lang={{ val: "en-US" }} />
  </CheckSlide>
);
