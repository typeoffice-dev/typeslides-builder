// shapes/connectors: writer/15_connectors slide 1, moved by 160 px right and 29 px down; shape ids are kept so each connector's stCxn and endCxn name a box
import { Connector, Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="shapes/connectors"
    title="Connectors"
    lookAt="straight, bent and curved connectors glued to the sides of the four boxes"
    background="#F2F2F2"
  >
    <Shape frame={moved({ x: 914400, y: 1188720, width: 2743200, height: 1097280 }, 1524000, 276225)} geometry="roundRect" fill="#4472C4" nvSpPr={{ cNvPr: { id: 3 } }} />
    <Shape frame={moved({ x: 914400, y: 1188720, width: 2743200, height: 1097280 }, 1524000, 276225)} geometry="rect" nvSpPr={{ cNvPr: { id: 4 }, cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "1. Plan" }] }] }} />
    <Shape frame={moved({ x: 4572000, y: 1188720, width: 2743200, height: 1097280 }, 1524000, 276225)} geometry="roundRect" fill="#ED7D31" nvSpPr={{ cNvPr: { id: 5 } }} />
    <Shape frame={moved({ x: 4572000, y: 1188720, width: 2743200, height: 1097280 }, 1524000, 276225)} geometry="rect" nvSpPr={{ cNvPr: { id: 6 }, cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "2. Design" }] }] }} />
    <Shape frame={moved({ x: 914400, y: 3200400, width: 2743200, height: 1097280 }, 1524000, 276225)} geometry="roundRect" fill="#70AD47" nvSpPr={{ cNvPr: { id: 7 } }} />
    <Shape frame={moved({ x: 914400, y: 3200400, width: 2743200, height: 1097280 }, 1524000, 276225)} geometry="rect" nvSpPr={{ cNvPr: { id: 8 }, cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "3. Build" }] }] }} />
    <Shape frame={moved({ x: 4572000, y: 3200400, width: 2743200, height: 1097280 }, 1524000, 276225)} geometry="roundRect" fill="#FFC000" nvSpPr={{ cNvPr: { id: 9 } }} />
    <Shape frame={moved({ x: 4572000, y: 3200400, width: 2743200, height: 1097280 }, 1524000, 276225)} geometry="rect" nvSpPr={{ cNvPr: { id: 10 }, cNvSpPr: { txBox: true } }} txBody={{ bodyPr: { anchor: "ctr" }, lstStyle: true, p: [{ pPr: { algn: "ctr" }, r: [{ rPr: { b: true, solidFill: { srgbClr: { val: "FFFFFF" } } }, t: "4. Deploy" }] }] }} />
    <Connector frame={moved({ x: 3657600, y: 1737360, width: 914400, height: 0 }, 1524000, 276225)} geometry="straightConnector1" line={{ width: 19050, color: "#7F7F7F" }} nvCxnSpPr={{ cNvCxnSpPr: { endCxn: { id: 5, idx: 1 }, stCxn: { id: 3, idx: 3 } }, cNvPr: { id: 11 } }} />
    <Connector frame={moved({ x: 2286000, y: 2286000, width: 0, height: 914400 }, 1524000, 276225)} geometry="bentConnector3" line={{ width: 19050, color: "#7F7F7F" }} nvCxnSpPr={{ cNvCxnSpPr: { endCxn: { id: 7, idx: 1 }, stCxn: { id: 3, idx: 3 } }, cNvPr: { id: 12 } }} />
    <Connector frame={moved({ x: 3657600, y: 3749040, width: 914400, height: 0 }, 1524000, 276225)} geometry="curvedConnector3" line={{ width: 19050, color: "#7F7F7F" }} nvCxnSpPr={{ cNvCxnSpPr: { endCxn: { id: 9, idx: 1 }, stCxn: { id: 7, idx: 3 } }, cNvPr: { id: 13 } }} />
  </CheckSlide>
);
