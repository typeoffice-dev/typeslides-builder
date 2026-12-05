// charts/pie-labels: 05_charts.pptx slide 3 moved by (0, 64) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="charts/pie-labels"
    title="Titled pie chart"
    lookAt="the four slices from twelve o'clock clockwise and the chart title; the data labels are deleted"
  >
    <Chart frame={moved({ x: 457200, y: 914400, width: 8229600, height: 3931920 }, 0, 609600)} spPr={{ noFill: true, ln: { noFill: true } }} chart={{ plotArea: { layout: true, pieChart: [{ dLbls: { delete: { val: true } }, ser: [{ cat: { strRef: { f: "Sheet1!$A$2:$A$5", strCache: { pt: [{ idx: 0, v: "US" }, { idx: 1, v: "EU" }, { idx: 2, v: "Asia" }, { idx: 3, v: "Other" }], ptCount: { val: 4 } } } }, idx: { val: 0 }, order: { val: 0 }, tx: { strRef: { f: "Sheet1!$B$1", strCache: { pt: [{ idx: 0, v: "Market" }], ptCount: { val: 1 } } } }, val: { numRef: { f: "Sheet1!$B$2:$B$5", numCache: { formatCode: "General", pt: [{ idx: 0, v: "42" }, { idx: 1, v: "28" }, { idx: 2, v: "22" }, { idx: 3, v: "8" }], ptCount: { val: 4 } } } } }] }] }, plotVisOnly: { val: true }, title: { overlay: { val: false }, tx: { rich: { bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Market Share" }] }] } } } }} lang={{ val: "en-US" }} />
  </CheckSlide>
);
