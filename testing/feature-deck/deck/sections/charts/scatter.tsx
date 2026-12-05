// charts/scatter: 24_charts_advanced.pptx slide 3 moved by (0, 64) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="charts/scatter"
    title="Scatter with lines"
    lookAt="the one series drawn as a smoothed line in green with blue diamond markers"
  >
    <Chart frame={moved({ x: 457200, y: 914400, width: 8229600, height: 3931920 }, 0, 609600)} spPr={{ noFill: true, ln: { noFill: true } }} chart={{ legend: { legendPos: { val: "b" } }, plotArea: { layout: true, scatterChart: [{ axId: [{ val: 1 }, { val: 2 }], dLbls: { delete: { val: true } }, scatterStyle: { val: "lineMarker" }, ser: [{ idx: { val: 0 }, order: { val: 0 }, spPr: { ln: { solidFill: { srgbClr: { val: "70AD47" } }, w: 19050 }, solidFill: { srgbClr: { val: "70AD47" } } }, tx: { strRef: { f: "Sheet1!$B$1", strCache: { pt: [{ idx: 0, v: "Campaign" }], ptCount: { val: 1 } } } }, xVal: { numRef: { f: "Sheet1!$A$2:$A$6", numCache: { formatCode: "General", pt: [{ idx: 0, v: "1" }, { idx: 1, v: "2.5" }, { idx: 2, v: "3.2" }, { idx: 3, v: "4.8" }, { idx: 4, v: "6" }], ptCount: { val: 5 } } } }, yVal: { numRef: { f: "Sheet1!$B$2:$B$6", numCache: { formatCode: "General", pt: [{ idx: 0, v: "12" }, { idx: 1, v: "28" }, { idx: 2, v: "31" }, { idx: 3, v: "47" }, { idx: 4, v: "52" }], ptCount: { val: 5 } } } } }] }], valAx: [{ axId: { val: 1 }, axPos: { val: "b" }, crossAx: { val: 2 }, majorTickMark: { val: "out" }, scaling: true, title: { overlay: { val: false }, tx: { rich: { bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Cost" }] }] } } } }, { axId: { val: 2 }, axPos: { val: "l" }, crossAx: { val: 1 }, majorTickMark: { val: "out" }, scaling: true, title: { overlay: { val: false }, tx: { rich: { bodyPr: { rot: -5400000, vert: "horz" }, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Reach" }] }] } } } }] }, plotVisOnly: { val: true }, title: { overlay: { val: false }, tx: { rich: { bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Cost against Reach" }] }] } } } }} lang={{ val: "en-US" }} />
  </CheckSlide>
);
