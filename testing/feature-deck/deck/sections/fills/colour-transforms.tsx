// fills/colour-transforms: drawingml slide 3, moved right by 8 px and down by 84 px
import { Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="fills/colour-transforms"
    title="Colour transforms"
    lookAt="redMod, inv and gray on linear light, as PowerPoint draws them"
  >
    <Shape name="redMod 200%" frame={moved({ x: 381000, y: 666750, width: 1143000, height: 1143000 }, 76200, 800100)} geometry="rect" spPr={{ solidFill: { srgbClr: { redMod: [{ val: 200000 }], val: "336699" } } }} txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", sz: 900 }, t: "redMod 200%" }] }] }} />
    <Shape name="hueOff 120deg" frame={moved({ x: 1714500, y: 666750, width: 1143000, height: 1143000 }, 76200, 800100)} geometry="rect" spPr={{ solidFill: { srgbClr: { hueOff: [{ val: 7200000 }], val: "336699" } } }} txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", sz: 900 }, t: "hueOff 120deg" }] }] }} />
    <Shape name="sat 0%" frame={moved({ x: 3048000, y: 666750, width: 1143000, height: 1143000 }, 76200, 800100)} geometry="rect" spPr={{ solidFill: { srgbClr: { sat: [{ val: 0 }], val: "336699" } } }} txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", sz: 900 }, t: "sat 0%" }] }] }} />
    <Shape name="comp" frame={moved({ x: 4381500, y: 666750, width: 1143000, height: 1143000 }, 76200, 800100)} geometry="rect" spPr={{ solidFill: { srgbClr: { comp: [true], val: "336699" } } }} txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", sz: 900 }, t: "comp" }] }] }} />
    <Shape name="inv" frame={moved({ x: 381000, y: 2190750, width: 1143000, height: 1143000 }, 76200, 800100)} geometry="rect" spPr={{ solidFill: { srgbClr: { inv: [true], val: "336699" } } }} txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", sz: 900 }, t: "inv" }] }] }} />
    <Shape name="gray" frame={moved({ x: 1714500, y: 2190750, width: 1143000, height: 1143000 }, 76200, 800100)} geometry="rect" spPr={{ solidFill: { srgbClr: { gray: [true], val: "336699" } } }} txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", sz: 900 }, t: "gray" }] }] }} />
    <Shape name="gamma" frame={moved({ x: 3048000, y: 2190750, width: 1143000, height: 1143000 }, 76200, 800100)} geometry="rect" spPr={{ solidFill: { srgbClr: { gamma: [true], val: "336699" } } }} txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", sz: 900 }, t: "gamma" }] }] }} />
    <Shape name="chain" frame={moved({ x: 4381500, y: 2190750, width: 1143000, height: 1143000 }, 76200, 800100)} geometry="rect" spPr={{ solidFill: { srgbClr: { choice: [{ redMod: { val: 150000 } }, { lumMod: { val: 70000 } }, { alpha: { val: 60000 } }], val: "336699" } } }} txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { lang: "en-US", sz: 900 }, t: "chain" }] }] }} />
  </CheckSlide>
);
