// motion/colour: a fill colour change, a font colour played word by word and an emphasis held until the next click
import { Shape } from "@typeslides/components";
import { CheckSlide } from "../../check";

const click = (id: number, effect: object) => ({
  cTn: { childTnLst: { par: [{ cTn: { childTnLst: { par: [effect] }, fill: "hold", id: id + 1, stCondLst: { cond: [{ delay: "0" }] } } }] }, fill: "hold", id, stCondLst: { cond: [{ delay: "indefinite" }] } },
});

const fillColour = {
  cTn: { childTnLst: { choice: [{ animClr: { clrSpc: "rgb", dir: "cw", cBhvr: { attrNameLst: { attrName: ["fillcolor"] }, cTn: { dur: "1000", fill: "hold", id: 6 }, tgtEl: { spTgt: { spid: "fill-box" } } }, to: { srgbClr: { val: "C00000" } } } }] }, fill: "hold", id: 5, nodeType: "clickEffect", presetClass: "emph", presetId: 1, presetSubtype: 2, stCondLst: { cond: [{ delay: "0" }] } },
};

const wordColour = {
  cTn: { childTnLst: { choice: [{ animClr: { clrSpc: "rgb", dir: "cw", cBhvr: { override: "childStyle", attrNameLst: { attrName: ["style.color"] }, cTn: { dur: "500", fill: "hold", id: 10 }, tgtEl: { spTgt: { spid: "words" } } }, to: { srgbClr: { val: "C00000" } } } }] }, fill: "hold", id: 9, iterate: { type: "wd", tmPct: { val: 10000 } }, nodeType: "clickEffect", presetClass: "emph", presetId: 3, presetSubtype: 2, stCondLst: { cond: [{ delay: "0" }] } },
};

const heldUntilNext = {
  cTn: { childTnLst: { choice: [{ set: { cBhvr: { attrNameLst: { attrName: ["style.opacity"] }, cTn: { dur: "indefinite", id: 14 }, tgtEl: { spTgt: { spid: "held-box" } } }, to: { strVal: { val: "0.5" } } } }] }, endCondLst: { cond: [{ delay: "0", evt: "onNext", tgtEl: { sldTgt: true } }] }, fill: "remove", id: 13, nodeType: "clickEffect", presetClass: "emph", presetId: 9, presetSubtype: 0, stCondLst: { cond: [{ delay: "0" }] } },
};

export default (
  <CheckSlide
    id="motion/colour"
    title="Colour, word and end condition effects"
    lookAt="the static slide: the blue box, the sentence and the green box drawn before any effect plays"
    timing={{ tnLst: { par: [{ cTn: { childTnLst: { seq: [{ cTn: { childTnLst: { par: [click(3, fillColour), click(7, wordColour), click(11, heldUntilNext)] }, dur: "indefinite", id: 2, nodeType: "mainSeq" }, concurrent: true, nextAc: "seek", nextCondLst: { cond: [{ delay: "0", evt: "onNext", tgtEl: { sldTgt: true } }] }, prevCondLst: { cond: [{ delay: "0", evt: "onPrev", tgtEl: { sldTgt: true } }] } }] }, dur: "indefinite", id: 1, nodeType: "tmRoot", restart: "never" } }] } }}
  >
    <Shape key="fill-box" name="fill-box" frame={{ x: 457200, y: 1600200, width: 2743200, height: 1371600 }} geometry="rect" fill="#4472C4" nvSpPr={{ cNvPr: { descr: "Blue box whose fill turns dark red" } }} />
    <Shape key="words" name="words" frame={{ x: 3657600, y: 1600200, width: 5029200, height: 1371600 }} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ t: "Each word turns red in turn" }] }] }} />
    <Shape key="held-box" name="held-box" frame={{ x: 457200, y: 3429000, width: 2743200, height: 1371600 }} geometry="rect" fill="#70AD47" nvSpPr={{ cNvPr: { descr: "Green box faded to half until the next click" } }} />
  </CheckSlide>
);
