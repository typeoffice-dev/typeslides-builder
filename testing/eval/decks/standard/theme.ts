// The theme of the default master: colors, fonts and formats.
import type {
  OfficeStyleSheetProps,
  SlideMasterTextStylesProps,
  TextCharacterPropertiesProps,
  TextListStyleProps,
  TextParagraphPropertiesProps,
} from "@typeslides/components";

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

const plainText: TextCharacterPropertiesProps = {
  sz: "18pt",
  kern: 1200,
  solidFill: { schemeClr: { val: "tx1" } },
  latin: { typeface: "+mn-lt" },
  ea: { typeface: "+mn-ea" },
  cs: { typeface: "+mn-cs" },
};
const titleText: TextCharacterPropertiesProps = {
  ...plainText,
  sz: "44pt",
  latin: { typeface: "+mj-lt" },
  ea: { typeface: "+mj-ea" },
  cs: { typeface: "+mj-cs" },
};

const plainLevel: TextParagraphPropertiesProps = {
  algn: "l",
  defTabSz: "72pt",
  rtl: false,
  eaLnBrk: true,
  latinLnBrk: false,
  hangingPunct: true,
  defRPr: plainText,
};
const bodyLevel: TextParagraphPropertiesProps = {
  ...plainLevel,
  indent: "-18pt",
  lnSpc: { spcPct: { val: "90%" } },
  spcBef: { spcPts: { val: 500 } },
  buFont: { typeface: "Arial" },
  buChar: { char: "•" },
};

// The levels of the text outside the title and body placeholders. A text style that is stated is
// the whole style, and what it leaves out is Arial in PowerPoint, so it states every level.
// Without a style PowerPoint breaks a Latin word at any character.
export const defaultTextLevels: TextListStyleProps = {
  lvl1pPr: { ...plainLevel, marL: "0pt" },
  lvl2pPr: { ...plainLevel, marL: "36pt" },
  lvl3pPr: { ...plainLevel, marL: "72pt" },
  lvl4pPr: { ...plainLevel, marL: "108pt" },
  lvl5pPr: { ...plainLevel, marL: "144pt" },
  lvl6pPr: { ...plainLevel, marL: "180pt" },
  lvl7pPr: { ...plainLevel, marL: "216pt" },
  lvl8pPr: { ...plainLevel, marL: "252pt" },
  lvl9pPr: { ...plainLevel, marL: "288pt" },
};

// The master's text styles: its titles, its bodies and the cells of tables.
export const defaultTextStyles: SlideMasterTextStylesProps = {
  titleStyle: {
    lvl1pPr: {
      ...plainLevel,
      lnSpc: { spcPct: { val: "90%" } },
      spcBef: { spcPct: { val: "0%" } },
      buNone: true,
      defRPr: titleText,
    },
  },
  bodyStyle: {
    lvl1pPr: { ...bodyLevel, marL: "18pt", spcBef: { spcPts: { val: 1000 } }, defRPr: { ...plainText, sz: "28pt" } },
    lvl2pPr: { ...bodyLevel, marL: "54pt", defRPr: { ...plainText, sz: "24pt" } },
    lvl3pPr: { ...bodyLevel, marL: "90pt", defRPr: { ...plainText, sz: "20pt" } },
    lvl4pPr: { ...bodyLevel, marL: "126pt" },
    lvl5pPr: { ...bodyLevel, marL: "162pt" },
    lvl6pPr: { ...bodyLevel, marL: "198pt" },
    lvl7pPr: { ...bodyLevel, marL: "234pt" },
    lvl8pPr: { ...bodyLevel, marL: "270pt" },
    lvl9pPr: { ...bodyLevel, marL: "306pt" },
  },
  otherStyle: defaultTextLevels,
};
