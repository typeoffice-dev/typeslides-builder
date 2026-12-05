// The theme of the default master: colors, fonts and formats.
import type { OfficeStyleSheetProps } from "@typeslides/components";

export const defaultTheme: OfficeStyleSheetProps = {
  name: "Default",
  themeElements: {
    clrScheme: {
      name: "Default",
      dk1: { srgbClr: { val: "1A1A1A" } },
      lt1: { srgbClr: { val: "FFFFFF" } },
      dk2: { srgbClr: { val: "1F4E79" } },
      lt2: { srgbClr: { val: "EDEFF2" } },
      accent1: { srgbClr: { val: "1F4E79" } },
      accent2: { srgbClr: { val: "ED7D31" } },
      accent3: { srgbClr: { val: "A5A5A5" } },
      accent4: { srgbClr: { val: "FFC000" } },
      accent5: { srgbClr: { val: "5B9BD5" } },
      accent6: { srgbClr: { val: "70AD47" } },
      hlink: { srgbClr: { val: "0563C1" } },
      folHlink: { srgbClr: { val: "954F72" } },
    },
    fontScheme: {
      name: "Default",
      majorFont: { latin: { typeface: "Calibri Light" }, ea: { typeface: "" }, cs: { typeface: "" } },
      minorFont: { latin: { typeface: "Calibri" }, ea: { typeface: "" }, cs: { typeface: "" } },
    },
    fmtScheme: {
      name: "Default",
      fillStyleLst: { solidFill: [{ schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }] },
      lnStyleLst: {
        ln: [
          { w: "0.5pt", solidFill: { schemeClr: { val: "phClr" } } },
          { w: "1pt", solidFill: { schemeClr: { val: "phClr" } } },
          { w: "1.5pt", solidFill: { schemeClr: { val: "phClr" } } },
        ],
      },
      effectStyleLst: { effectStyle: [{ effectLst: true }, { effectLst: true }, { effectLst: true }] },
      bgFillStyleLst: { solidFill: [{ schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }, { schemeClr: { val: "phClr" } }] },
    },
  },
};
