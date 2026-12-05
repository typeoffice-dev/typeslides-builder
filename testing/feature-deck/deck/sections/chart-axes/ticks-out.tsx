// chart-axes/ticks-out: chart-tick-marks.pptx slide 3 moved by (8, 120) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="chart-axes/ticks-out"
    title="Tick marks out, every second tick"
    lookAt="the outside major and crossing minor ticks on every second category, the reversed categories and the value axis on the right"
  >
    <Chart name="Every second tick" frame={moved({ x: 381000, y: 381000, width: 8382000, height: 4381500 }, 76200, 1143000)} chart={{ autoTitleDeleted: { val: true }, plotArea: { barChart: [{ axId: [{ val: 111111111 }, { val: 222222222 }], barDir: { val: "col" }, dLbls: { showBubbleSize: { val: false }, showCatName: { val: false }, showLegendKey: { val: false }, showPercent: { val: false }, showSerName: { val: false }, showVal: { val: false } }, gapWidth: { val: 150 }, grouping: { val: "clustered" }, ser: [{ cat: { strLit: { pt: [{ idx: 0, v: "A" }, { idx: 1, v: "B" }, { idx: 2, v: "C" }, { idx: 3, v: "D" }, { idx: 4, v: "E" }, { idx: 5, v: "F" }], ptCount: { val: 6 } } }, idx: { val: 0 }, order: { val: 0 }, spPr: { solidFill: { srgbClr: { val: "4472C4" } } }, tx: { v: "S1" }, val: { numLit: { formatCode: "General", pt: [{ idx: 0, v: "12" }, { idx: 1, v: "30" }, { idx: 2, v: "22" }, { idx: 3, v: "40" }, { idx: 4, v: "18" }, { idx: 5, v: "35" }], ptCount: { val: 6 } } } }], varyColors: { val: false } }], choice2: [{ catAx: { auto: { val: true }, axId: { val: 111111111 }, axPos: { val: "b" }, crossAx: { val: 222222222 }, crosses: { val: "autoZero" }, delete: { val: false }, lblAlgn: { val: "ctr" }, lblOffset: { val: 100 }, majorTickMark: { val: "out" }, minorTickMark: { val: "cross" }, noMultiLvlLbl: { val: false }, numFmt: { formatCode: "General", sourceLinked: true }, scaling: { orientation: { val: "maxMin" } }, tickLblPos: { val: "nextTo" }, tickMarkSkip: { val: 2 } } }, { valAx: { axId: { val: 222222222 }, axPos: { val: "r" }, crossAx: { val: 111111111 }, crossBetween: { val: "between" }, crosses: { val: "autoZero" }, delete: { val: false }, majorTickMark: { val: "none" }, minorTickMark: { val: "none" }, numFmt: { formatCode: "General", sourceLinked: true }, scaling: { max: { val: 60 }, min: { val: 0 }, orientation: { val: "minMax" } }, tickLblPos: { val: "nextTo" } } }], layout: true }, plotVisOnly: { val: true } }} roundedCorners={{ val: false }} workbook={false} />
  </CheckSlide>
);
