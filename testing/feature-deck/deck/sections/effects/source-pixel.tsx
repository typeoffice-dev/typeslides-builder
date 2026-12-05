// effects/source-pixel: source-pixel-effects slide 1, moved down by 120 px (whole 8 px pattern cells); its third row (overlay three) set right of the second
import { Picture, Shape } from "@typeslides/components";
import { CheckSlide, moved } from "../../check";

export default (
  <CheckSlide
    id="effects/source-pixel"
    title="Effects keyed on picture pixels"
    lookAt="colour change, alpha modulation by an offset copy, fill overlays"
  >
    <Picture name="plain" frame={moved({ x: 381000, y: 381000, width: 1524000, height: 1524000 }, 0, 1143000)} geometry="rect" blipFill={{ blip: { rEmbed: "media/effects-quadrants16.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="colour change opaque" frame={moved({ x: 2476500, y: 381000, width: 1524000, height: 1524000 }, 0, 1143000)} geometry="rect" blipFill={{ blip: { clrChange: [{ clrFrom: { srgbClr: { val: "FF0000" } }, clrTo: { srgbClr: { val: "00FFFF" } } }], rEmbed: "media/effects-quadrants16.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="colour change half" frame={moved({ x: 4572000, y: 381000, width: 1524000, height: 1524000 }, 0, 1143000)} geometry="rect" blipFill={{ blip: { clrChange: [{ clrFrom: { srgbClr: { val: "FF0000" } }, clrTo: { srgbClr: { alpha: [{ val: 50000 }], val: "00FFFF" } } }], rEmbed: "media/effects-quadrants16.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Picture name="copy along x" frame={moved({ x: 6667500, y: 381000, width: 1524000, height: 1524000 }, 0, 1143000)} geometry="rect" blipFill={{ blip: { alphaMod: [{ cont: { relOff: [{ tx: 25000, ty: 0 }], type: "tree" } }], rEmbed: "media/effects-quadrants16.png" }, stretch: { fillRect: true } }} nvPicPr={{ cNvPicPr: true }} />
    <Shape name="outset rectangle" frame={moved({ x: 571500, y: 2857500, width: 1524000, height: 952500 }, 0, 1143000)} geometry="rect" fill="#0000FF" line="none" spPr={{ effectDag: { alphaOutset: [{ rad: 95250 }], type: "tree" } }} />
    <Shape name="outset ellipse" frame={moved({ x: 2857500, y: 2857500, width: 1524000, height: 952500 }, 0, 1143000)} geometry="ellipse" fill="#0000FF" line="none" spPr={{ effectDag: { alphaOutset: [{ rad: 95250 }], type: "tree" } }} />
    <Shape name="overlay one" frame={moved({ x: 5267325, y: 2828925, width: 1524000, height: 952500 }, 0, 1143000)} geometry="rect" fill="#0000FF" line="none" spPr={{ effectLst: { fillOverlay: { blend: "mult", pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "000000" } }, prst: "dkDnDiag" } } } }} />
    <Shape name="overlay two" frame={moved({ x: 7210425, y: 2867025, width: 1524000, height: 952500 }, 0, 1143000)} geometry="rect" fill="#0000FF" line="none" spPr={{ effectLst: { fillOverlay: { blend: "mult", pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "000000" } }, prst: "dkDnDiag" } } } }} />
    <Shape name="overlay three" frame={moved({ x: 581025, y: 4791075, width: 1524000, height: 952500 }, 9448800, -838200)} geometry="rect" fill="#0000FF" line="none" spPr={{ effectLst: { fillOverlay: { blend: "mult", pattFill: { bgClr: { srgbClr: { val: "FFFFFF" } }, fgClr: { srgbClr: { val: "000000" } }, prst: "dkDnDiag" } } } }} />
  </CheckSlide>
);
