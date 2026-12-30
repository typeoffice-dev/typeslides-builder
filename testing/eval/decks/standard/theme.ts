// The theme of the default master: colors, fonts and formats.
import type {
  LevelStyle,
  OfficeStyleSheetProps,
  SlideMasterTextStylesProps,
  TextCharacterPropertiesProps,
  TextListStyleProps,
  TextParagraphPropertiesProps,
  TextStyles,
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

const plainLevel: TextParagraphPropertiesProps = {
  algn: "l",
  defTabSz: "72pt",
  rtl: false,
  eaLnBrk: true,
  latinLnBrk: false,
  hangingPunct: true,
  defRPr: plainText,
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

const bodyLevel: LevelStyle = {
  align: "left",
  indent: "-18pt",
  lineSpacing: "90%",
  spaceBefore: "5pt",
  bullet: { char: "•", font: "Arial" },
  size: "18pt",
  color: { scheme: "tx1" },
  latin: "+mn-lt",
  ea: "+mn-ea",
  cs: "+mn-cs",
};

// The styles of the master's titles and bodies.
export const defaultTextStyles: TextStyles = {
  title: {
    levels: [
      {
        align: "left",
        lineSpacing: "90%",
        spaceBefore: "0%",
        bullet: "none",
        size: "44pt",
        color: { scheme: "tx1" },
        latin: "+mj-lt",
        ea: "+mj-ea",
        cs: "+mj-cs",
      },
    ],
  },
  body: {
    levels: [
      { ...bodyLevel, marginLeft: "18pt", spaceBefore: "10pt", size: "28pt" },
      { ...bodyLevel, marginLeft: "54pt", size: "24pt" },
      { ...bodyLevel, marginLeft: "90pt", size: "20pt" },
      { ...bodyLevel, marginLeft: "126pt" },
      { ...bodyLevel, marginLeft: "162pt" },
      { ...bodyLevel, marginLeft: "198pt" },
      { ...bodyLevel, marginLeft: "234pt" },
      { ...bodyLevel, marginLeft: "270pt" },
      { ...bodyLevel, marginLeft: "306pt" },
    ],
  },
};

// What `textStyles` has no prop for: whole Latin words, kerned from 12 pt, on every level.
const wholeWords: TextParagraphPropertiesProps = {
  defTabSz: "72pt",
  rtl: false,
  eaLnBrk: true,
  latinLnBrk: false,
  hangingPunct: true,
  defRPr: { kern: 1200 },
};

// What the master states beside `defaultTextStyles`: the rest of its titles and bodies, and the
// text of table cells.
export const defaultOtherStyles: SlideMasterTextStylesProps = {
  titleStyle: { lvl1pPr: wholeWords },
  bodyStyle: {
    lvl1pPr: wholeWords,
    lvl2pPr: wholeWords,
    lvl3pPr: wholeWords,
    lvl4pPr: wholeWords,
    lvl5pPr: wholeWords,
    lvl6pPr: wholeWords,
    lvl7pPr: wholeWords,
    lvl8pPr: wholeWords,
    lvl9pPr: wholeWords,
  },
  otherStyle: defaultTextLevels,
};
