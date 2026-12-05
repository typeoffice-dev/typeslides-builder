// charts/column-labels-2: 30_pitch_deck.pptx slide 4 moved by (0, 40) px
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="charts/column-labels-2"
    title="Titled column chart without labels"
    lookAt="the four teal columns under the chart title, with the data labels and the axes deleted"
  >
    <Chart frame={moved({ x: 457200, y: 1097280, width: 8229600, height: 3657600 }, 0, 381000)} spPr={{ noFill: true, ln: { noFill: true } }} chart={{ plotArea: { barChart: [{ axId: [{ val: 1 }, { val: 2 }], barDir: { val: "col" }, dLbls: { delete: { val: true } }, ser: [{ cat: { strRef: { f: "Sheet1!$A$2:$A$5", strCache: { pt: [{ idx: 0, v: "FY22" }, { idx: 1, v: "FY23" }, { idx: 2, v: "FY24" }, { idx: 3, v: "FY25" }], ptCount: { val: 4 } } } }, idx: { val: 0 }, order: { val: 0 }, spPr: { ln: { solidFill: { srgbClr: { val: "00B4D8" } } }, solidFill: { srgbClr: { val: "00B4D8" } } }, tx: { strRef: { f: "Sheet1!$B$1", strCache: { pt: [{ idx: 0, v: "Bookings" }], ptCount: { val: 1 } } } }, val: { numRef: { f: "Sheet1!$B$2:$B$5", numCache: { formatCode: "General", pt: [{ idx: 0, v: "1.2" }, { idx: 1, v: "2.1" }, { idx: 2, v: "3.4" }, { idx: 3, v: "5.8" }], ptCount: { val: 4 } } } } }] }], choice2: [{ catAx: { auto: { val: true }, axId: { val: 1 }, axPos: { val: "b" }, crossAx: { val: 2 }, lblAlgn: { val: "ctr" }, lblOffset: { val: 100 }, scaling: true } }, { valAx: { axId: { val: 2 }, axPos: { val: "l" }, crossAx: { val: 1 }, scaling: true } }], layout: true }, plotVisOnly: { val: true }, title: { overlay: { val: false }, tx: { rich: { bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Bookings, millions" }] }] } } } }} lang={{ val: "en-US" }} />
  </CheckSlide>
);
