// charts/doughnut: 24_charts_advanced.pptx slide 2 moved by (0, 64) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="charts/doughnut"
    title="Doughnut"
    lookAt="the three segments from twelve o'clock, the hole size and the legend under the ring"
  >
    <Chart frame={moved({ x: 457200, y: 914400, width: 8229600, height: 3931920 }, 0, 609600)} spPr={{ noFill: true, ln: { noFill: true } }} chart={{ legend: { legendPos: { val: "b" } }, plotArea: { doughnutChart: [{ dLbls: { delete: { val: true } }, holeSize: { val: 55 }, ser: [{ cat: { strRef: { f: "Sheet1!$A$2:$A$4", strCache: { pt: [{ idx: 0, v: "Build" }, { idx: 1, v: "Run" }, { idx: 2, v: "Change" }], ptCount: { val: 3 } } } }, idx: { val: 0 }, order: { val: 0 }, tx: { strRef: { f: "Sheet1!$B$1", strCache: { pt: [{ idx: 0, v: "Spend" }], ptCount: { val: 1 } } } }, val: { numRef: { f: "Sheet1!$B$2:$B$4", numCache: { formatCode: "General", pt: [{ idx: 0, v: "48" }, { idx: 1, v: "32" }, { idx: 2, v: "20" }], ptCount: { val: 3 } } } } }] }], layout: true }, plotVisOnly: { val: true }, title: { overlay: { val: false }, tx: { rich: { bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Spend" }] }] } } } }} lang={{ val: "en-US" }} />
  </CheckSlide>
);
