// charts/pie-labels-2: 32_educational.pptx slide 4 moved by (0, 144) px: the heading, the pie chart and the side panel
import { Shape } from "@typeslides/components";
import { Chart } from "@typeslides/components/primitives/chart";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="charts/pie-labels-2"
    title="Pie chart with point colours on a dark slide"
    lookAt="the slice colours each data point states and the chart title on the 0B0C10 background, beside the side panel's heading and text"
    background="#0B0C10"
    textColor="#FFFFFF"
  >
    <Shape frame={moved({ x: 457200, y: 137160, width: 8229600, height: 365760 }, 0, 1371600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFD700" } }, sz: 1200 }, t: "MASS DISTRIBUTION" }] }] }} />
    <Shape frame={moved({ x: 457200, y: 411480, width: 8229600, height: 514350 }, 0, 1371600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } }, sz: 2600 }, t: "Where Is All the Mass?" }] }] }} />
    <Chart frame={moved({ x: 457200, y: 1005840, width: 5029200, height: 3840480 }, 0, 1371600)} spPr={{ noFill: true, ln: { noFill: true } }} chart={{ plotArea: { layout: true, pieChart: [{ dLbls: { delete: { val: true } }, ser: [{ cat: { strRef: { f: "Sheet1!$A$2:$A$9", strCache: { pt: [{ idx: 0, v: "Mercury" }, { idx: 1, v: "Venus" }, { idx: 2, v: "Earth" }, { idx: 3, v: "Mars" }, { idx: 4, v: "Jupiter" }, { idx: 5, v: "Saturn" }, { idx: 6, v: "Uranus" }, { idx: 7, v: "Neptune" }], ptCount: { val: 8 } } } }, idx: { val: 0 }, order: { val: 0 }, tx: { strRef: { f: "Sheet1!$B$1", strCache: { pt: [{ idx: 0, v: "Mass Share" }], ptCount: { val: 1 } } } }, val: { numRef: { f: "Sheet1!$B$2:$B$9", numCache: { formatCode: "General", pt: [{ idx: 0, v: "0.025" }, { idx: 1, v: "0.37" }, { idx: 2, v: "0.45" }, { idx: 3, v: "0.048" }, { idx: 4, v: "71.2" }, { idx: 5, v: "21.3" }, { idx: 6, v: "2.6" }, { idx: 7, v: "3.8" }], ptCount: { val: 8 } } } } }] }] }, plotVisOnly: { val: true }, title: { overlay: { val: false }, tx: { rich: { bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US" }, t: "Planetary Mass Distribution (%)" }] }] } } } }} lang={{ val: "en-US" }} />
    <Shape frame={moved({ x: 5760720, y: 1097280, width: 3017520, height: 3474720 }, 0, 1371600)} fill="#1A1B2E" spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 2424", name: "adj" }] }, prst: "roundRect" } }} />
    <Shape frame={moved({ x: 5943600, y: 1280160, width: 2651760, height: 365760 }, 0, 1371600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFD700" } }, sz: 1600 }, t: "Key Insight" }] }] }} />
    <Shape frame={moved({ x: 5943600, y: 1737360, width: 2651760, height: 2560320 }, 0, 1371600)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { solidFill: { srgbClr: { val: "8892A0" } }, sz: 1100 }, t: "Jupiter alone contains more than twice the mass of all other planets combined!" }] }, true, { r: [{ rPr: { solidFill: { srgbClr: { val: "8892A0" } }, sz: 1100 }, t: "The four inner rocky planets (Mercury, Venus, Earth, Mars) make up less than 1% of the total planetary mass." }] }] }} />
  </CheckSlide>
);
