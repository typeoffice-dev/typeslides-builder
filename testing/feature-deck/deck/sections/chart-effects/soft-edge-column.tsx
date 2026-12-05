// chart-effects/soft-edge-column: soft-edges.pptx slide 2 moved by (8, 120) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="chart-effects/soft-edge-column"
    title="Soft edges on columns"
    lookAt="the 3 pt soft edge on the first series and the 8 pt soft edge with an inner shadow on the second"
  >
    <Chart name="Soft columns" frame={moved({ x: 381000, y: 381000, width: 8382000, height: 4381500 }, 76200, 1143000)} chart={{ autoTitleDeleted: { val: true }, plotArea: { barChart: [{ axId: [{ val: 111111111 }, { val: 222222222 }], barDir: { val: "col" }, dLbls: { showBubbleSize: { val: false }, showCatName: { val: false }, showLegendKey: { val: false }, showPercent: { val: false }, showSerName: { val: false }, showVal: { val: false } }, gapWidth: { val: 40 }, grouping: { val: "clustered" }, ser: [{ cat: { strLit: { pt: [{ idx: 0, v: "A" }, { idx: 1, v: "B" }, { idx: 2, v: "C" }], ptCount: { val: 3 } } }, idx: { val: 0 }, order: { val: 0 }, spPr: { effectLst: { softEdge: { rad: 38100 } }, solidFill: { srgbClr: { val: "4472C4" } } }, tx: { v: "S1" }, val: { numLit: { formatCode: "General", pt: [{ idx: 0, v: "30" }, { idx: 1, v: "42" }, { idx: 2, v: "18" }], ptCount: { val: 3 } } } }, { cat: { strLit: { pt: [{ idx: 0, v: "A" }, { idx: 1, v: "B" }, { idx: 2, v: "C" }], ptCount: { val: 3 } } }, idx: { val: 1 }, order: { val: 1 }, spPr: { effectLst: { innerShdw: { blurRad: 101600, dir: 2700000, dist: 76200, srgbClr: { val: "000000" } }, softEdge: { rad: 101600 } }, solidFill: { srgbClr: { val: "ED7D31" } } }, tx: { v: "S2" }, val: { numLit: { formatCode: "General", pt: [{ idx: 0, v: "36" }, { idx: 1, v: "48" }, { idx: 2, v: "24" }], ptCount: { val: 3 } } } }], varyColors: { val: false } }], choice2: [{ catAx: { axId: { val: 111111111 }, axPos: { val: "b" }, crossAx: { val: 222222222 }, crosses: { val: "autoZero" }, delete: { val: true }, scaling: { orientation: { val: "minMax" } } } }, { valAx: { axId: { val: 222222222 }, axPos: { val: "l" }, crossAx: { val: 111111111 }, crossBetween: { val: "between" }, crosses: { val: "autoZero" }, delete: { val: true }, scaling: { max: { val: 60 }, min: { val: 0 }, orientation: { val: "minMax" } } } }], layout: true }, plotVisOnly: { val: true } }} roundedCorners={{ val: false }} workbook={false} />
  </CheckSlide>
);
