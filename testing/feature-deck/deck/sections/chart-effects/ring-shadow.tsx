// chart-effects/ring-shadow: chart-ring-area-shadows.pptx slide 1 moved by (8, 120) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="chart-effects/ring-shadow"
    title="Doughnut shadow, flipped"
    lookAt="the unblurred shadow flipped under the ring and leaning right, cut at the chart frame's bottom"
  >
    <Chart name="Flipped doughnut" frame={moved({ x: 381000, y: 381000, width: 8382000, height: 4381500 }, 76200, 1143000)} chart={{ autoTitleDeleted: { val: true }, plotArea: { doughnutChart: [{ dLbls: { showBubbleSize: { val: false }, showCatName: { val: false }, showLegendKey: { val: false }, showPercent: { val: false }, showSerName: { val: false }, showVal: { val: false } }, firstSliceAng: { val: 0 }, holeSize: { val: 50 }, ser: [{ cat: { strLit: { pt: [{ idx: 0, v: "A" }, { idx: 1, v: "B" }, { idx: 2, v: "C" }], ptCount: { val: 3 } } }, idx: { val: 0 }, order: { val: 0 }, spPr: { effectLst: { outerShdw: { algn: "b", blurRad: 0, dir: 0, dist: 0, kx: 1200000, rotWithShape: false, srgbClr: { alpha: [{ val: 60000 }], val: "000000" }, sy: -60000 } } }, tx: { v: "S1" }, val: { numLit: { formatCode: "General", pt: [{ idx: 0, v: "30" }, { idx: 1, v: "42" }, { idx: 2, v: "18" }], ptCount: { val: 3 } } } }], varyColors: { val: true } }], layout: true }, plotVisOnly: { val: true } }} roundedCorners={{ val: false }} workbook={false} />
  </CheckSlide>
);
