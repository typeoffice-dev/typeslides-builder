// chart-axes/gridlines-line: chart-gridlines.pptx slide 3 moved by (8, 120) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="chart-axes/gridlines-line"
    title="Major and minor gridlines, lines"
    lookAt="the value gridlines every 10, the black major and grey minor category gridlines, and the points on the gridlines"
  >
    <Chart name="Line" frame={moved({ x: 381000, y: 381000, width: 8382000, height: 4381500 }, 76200, 1143000)} chart={{ autoTitleDeleted: { val: true }, plotArea: { choice2: [{ catAx: { auto: { val: true }, axId: { val: 111111111 }, axPos: { val: "b" }, crossAx: { val: 222222222 }, crosses: { val: "autoZero" }, delete: { val: false }, lblAlgn: { val: "ctr" }, lblOffset: { val: 100 }, majorGridlines: true, majorTickMark: { val: "out" }, minorGridlines: true, minorTickMark: { val: "none" }, noMultiLvlLbl: { val: false }, numFmt: { formatCode: "General", sourceLinked: true }, scaling: { orientation: { val: "minMax" } }, tickLblPos: { val: "nextTo" } } }, { valAx: { axId: { val: 222222222 }, axPos: { val: "l" }, crossAx: { val: 111111111 }, crossBetween: { val: "midCat" }, crosses: { val: "autoZero" }, delete: { val: false }, majorGridlines: true, majorTickMark: { val: "out" }, minorTickMark: { val: "none" }, numFmt: { formatCode: "General", sourceLinked: true }, scaling: { max: { val: 60 }, min: { val: 0 }, orientation: { val: "minMax" } }, tickLblPos: { val: "nextTo" } } }], layout: true, lineChart: [{ axId: [{ val: 111111111 }, { val: 222222222 }], dLbls: { showBubbleSize: { val: false }, showCatName: { val: false }, showLegendKey: { val: false }, showPercent: { val: false }, showSerName: { val: false }, showVal: { val: false } }, grouping: { val: "standard" }, marker: { val: true }, ser: [{ cat: { strLit: { pt: [{ idx: 0, v: "A" }, { idx: 1, v: "B" }, { idx: 2, v: "C" }], ptCount: { val: 3 } } }, idx: { val: 0 }, order: { val: 0 }, smooth: { val: false }, spPr: { effectLst: true, ln: { solidFill: { srgbClr: { val: "4472C4" } }, w: 28575 } }, tx: { v: "S1" }, val: { numLit: { formatCode: "General", pt: [{ idx: 0, v: "30" }, { idx: 1, v: "42" }, { idx: 2, v: "18" }], ptCount: { val: 3 } } } }], smooth: { val: false }, varyColors: { val: false } }] }, plotVisOnly: { val: true } }} roundedCorners={{ val: false }} workbook={false} />
  </CheckSlide>
);
