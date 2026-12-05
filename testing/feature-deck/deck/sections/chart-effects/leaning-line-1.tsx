// chart-effects/leaning-line-1: chart-leaning-shadows.pptx slide 1 moved by (8, 120) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="chart-effects/leaning-line-1"
    title="Leaning shadow, line"
    lookAt="the blurred half-height shadow of the line leaning from its last point"
  >
    <Chart name="Leaning line" frame={moved({ x: 381000, y: 381000, width: 8382000, height: 4381500 }, 76200, 1143000)} chart={{ autoTitleDeleted: { val: true }, plotArea: { choice2: [{ catAx: { axId: { val: 111111111 }, axPos: { val: "b" }, crossAx: { val: 222222222 }, crosses: { val: "autoZero" }, delete: { val: true }, scaling: { orientation: { val: "minMax" } } } }, { valAx: { axId: { val: 222222222 }, axPos: { val: "l" }, crossAx: { val: 111111111 }, crossBetween: { val: "between" }, crosses: { val: "autoZero" }, delete: { val: true }, scaling: { max: { val: 60 }, min: { val: 0 }, orientation: { val: "minMax" } } } }], layout: true, lineChart: [{ axId: [{ val: 111111111 }, { val: 222222222 }], dLbls: { showBubbleSize: { val: false }, showCatName: { val: false }, showLegendKey: { val: false }, showPercent: { val: false }, showSerName: { val: false }, showVal: { val: false } }, grouping: { val: "standard" }, marker: { val: true }, ser: [{ cat: { strLit: { pt: [{ idx: 0, v: "A" }, { idx: 1, v: "B" }, { idx: 2, v: "C" }], ptCount: { val: 3 } } }, idx: { val: 0 }, marker: { symbol: { val: "none" } }, order: { val: 0 }, smooth: { val: true }, spPr: { effectLst: { outerShdw: { algn: "bl", blurRad: 76200, dir: 0, dist: 0, kx: -1200000, rotWithShape: false, srgbClr: { alpha: [{ val: 60000 }], val: "000000" }, sx: 100000, sy: 50000 } }, ln: { cap: "rnd", round: true, solidFill: { srgbClr: { val: "4472C4" } }, w: 50800 } }, tx: { v: "S1" }, val: { numLit: { formatCode: "General", pt: [{ idx: 0, v: "30" }, { idx: 1, v: "42" }, { idx: 2, v: "18" }], ptCount: { val: 3 } } } }], smooth: { val: false }, varyColors: { val: false } }] }, plotVisOnly: { val: true } }} roundedCorners={{ val: false }} workbook={false} />
  </CheckSlide>
);
