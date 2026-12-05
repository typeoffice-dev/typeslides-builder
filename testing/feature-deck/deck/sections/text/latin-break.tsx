// text/latin-break: writer-31 slide 2's summary card, once stating latinLnBrk 1 (moved up by 176 px) and once 0, and a Latin and Korean paragraph both ways
import { P, R, Shape, TextBox } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="text/latin-break"
    title="Latin words at the line end"
    lookAt="the upper card (latinLnBrk 1) breaks inside a word, the lower (latinLnBrk 0) keeps every word whole; the same in the mixed boxes"
    background="#F4F6F8"
  >
    <Shape frame={moved({ x: 457200, y: 3200400, width: 8229600, height: 1371600 }, 0, -1676400)} fill="#FFFFFF" line={{ width: 12700, color: "#D0D5DD" }} spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 4000", name: "adj" }] }, prst: "roundRect" } }} />
    <Shape frame={moved({ x: 731520, y: 3383280, width: 7680960, height: 1005840 }, 0, -1676400)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { latinLnBrk: true }, r: [{ rPr: { solidFill: { srgbClr: { val: "2C3E50" } }, sz: 1200 }, t: "Q4 marked our strongest quarter with revenue exceeding targets by 8%. Customer acquisition accelerated driven by the new enterprise tier launch in October. Retention dipped slightly due to seasonal churn in the SMB segment, but enterprise retention remains at 98.5%." }] }] }} />
    <Shape frame={moved({ x: 457200, y: 3200400, width: 8229600, height: 1371600 }, 0, 0)} fill="#FFFFFF" line={{ width: 12700, color: "#D0D5DD" }} spPr={{ prstGeom: { avLst: { gd: [{ fmla: "val 4000", name: "adj" }] }, prst: "roundRect" } }} />
    <Shape frame={moved({ x: 731520, y: 3383280, width: 7680960, height: 1005840 }, 0, 0)} geometry="rect" nvSpPr={{ cNvSpPr: { txBox: true } }} txBody={{ bodyPr: true, lstStyle: true, p: [{ pPr: { latinLnBrk: false }, r: [{ rPr: { solidFill: { srgbClr: { val: "2C3E50" } }, sz: 1200 }, t: "Q4 marked our strongest quarter with revenue exceeding targets by 8%. Customer acquisition accelerated driven by the new enterprise tier launch in October. Retention dipped slightly due to seasonal churn in the SMB segment, but enterprise retention remains at 98.5%." }] }] }} />
    <TextBox name="Mixed, latinLnBrk 1" frame={{ x: "0.5in", y: "5.25in", width: "3in", height: "1.75in" }}>
      <P pPr={{ latinLnBrk: true }}>
        <R size="16pt" lang="en-US" font={{ latin: "Calibri", ea: "Noto Sans CJK KR" }}>Words such as internationalization and </R>
        <R size="16pt" lang="ko-KR" font={{ latin: "Calibri", ea: "Noto Sans CJK KR" }}>한국어 문장이</R>
        <R size="16pt" lang="en-US" font={{ latin: "Calibri", ea: "Noto Sans CJK KR" }}> break inside a word here.</R>
      </P>
    </TextBox>
    <TextBox name="Mixed, latinLnBrk 0" frame={{ x: "4.583in", y: "5.25in", width: "3in", height: "1.75in" }}>
      <P pPr={{ latinLnBrk: false }}>
        <R size="16pt" lang="en-US" font={{ latin: "Calibri", ea: "Noto Sans CJK KR" }}>Words such as internationalization and </R>
        <R size="16pt" lang="ko-KR" font={{ latin: "Calibri", ea: "Noto Sans CJK KR" }}>한국어 문장이</R>
        <R size="16pt" lang="en-US" font={{ latin: "Calibri", ea: "Noto Sans CJK KR" }}> stay whole here.</R>
      </P>
    </TextBox>
  </CheckSlide>
);
