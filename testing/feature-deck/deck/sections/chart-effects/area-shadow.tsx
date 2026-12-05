// chart-effects/area-shadow: chart-ring-area-shadows.pptx slide 2 moved by (8, 120) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="chart-effects/area-shadow"
    title="Area shadow, leaning"
    lookAt="the blurred half-height shadow leaning left behind the area's right edge"
  >
    <Chart name="Leaning areas" frame={moved({ x: 381000, y: 381000, width: 8382000, height: 4381500 }, 76200, 1143000)} chart={{ autoTitleDeleted: { val: true }, plotArea: { areaChart: [{ axId: [{ val: 111111111 }, { val: 222222222 }], dLbls: { showBubbleSize: { val: false }, showCatName: { val: false }, showLegendKey: { val: false }, showPercent: { val: false }, showSerName: { val: false }, showVal: { val: false } }, grouping: { val: "standard" }, ser: [{ cat: { strLit: { pt: [{ idx: 0, v: "A" }, { idx: 1, v: "B" }, { idx: 2, v: "C" }], ptCount: { val: 3 } } }, idx: { val: 0 }, order: { val: 0 }, spPr: { effectLst: { outerShdw: { algn: "bl", blurRad: 76200, dir: 0, dist: 0, kx: -1200000, rotWithShape: false, srgbClr: { alpha: [{ val: 60000 }], val: "000000" }, sx: 100000, sy: 50000 } }, solidFill: { srgbClr: { val: "4472C4" } } }, tx: { v: "S1" }, val: { numLit: { formatCode: "General", pt: [{ idx: 0, v: "30" }, { idx: 1, v: "42" }, { idx: 2, v: "18" }], ptCount: { val: 3 } } } }, { cat: { strLit: { pt: [{ idx: 0, v: "A" }, { idx: 1, v: "B" }, { idx: 2, v: "C" }], ptCount: { val: 3 } } }, idx: { val: 1 }, order: { val: 1 }, spPr: { effectLst: { outerShdw: { algn: "bl", blurRad: 76200, dir: 0, dist: 0, kx: -1200000, rotWithShape: false, srgbClr: { alpha: [{ val: 60000 }], val: "000000" }, sx: 100000, sy: 50000 } }, solidFill: { srgbClr: { val: "ED7D31" } } }, tx: { v: "S2" }, val: { numLit: { formatCode: "General", pt: [{ idx: 0, v: "36" }, { idx: 1, v: "48" }, { idx: 2, v: "24" }], ptCount: { val: 3 } } } }], varyColors: { val: false } }], choice2: [{ catAx: { axId: { val: 111111111 }, axPos: { val: "b" }, crossAx: { val: 222222222 }, crosses: { val: "autoZero" }, delete: { val: true }, scaling: { orientation: { val: "minMax" } } } }, { valAx: { axId: { val: 222222222 }, axPos: { val: "l" }, crossAx: { val: 111111111 }, crossBetween: { val: "between" }, crosses: { val: "autoZero" }, delete: { val: true }, scaling: { max: { val: 60 }, min: { val: 0 }, orientation: { val: "minMax" } } } }], layout: true }, plotVisOnly: { val: true } }} roundedCorners={{ val: false }} workbook={false} />
  </CheckSlide>
);
