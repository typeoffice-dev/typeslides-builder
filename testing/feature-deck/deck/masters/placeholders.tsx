// What every master of the deck shares: the title and look-at placeholders at the positions of
// layout check, and the text styles that size them.
import { Shape } from "@typeslides/components";
import type { SlideMasterTextStylesProps } from "@typeslides/components";
import { officeTextStyles } from "../theme";

/** The title placeholder (28 pt) and the look-at body placeholder (idx 1, 14 pt, no bullet). */
export function checkPlaceholders() {
  return [
    <Shape
      key="title"
      name="Title"
      placeholder={{ type: "title" }}
      frame={{ x: "0.5in", y: "0.3in", width: "12.333in", height: "0.8in" }}
      txBody={{ bodyPr: { anchor: "b" }, lstStyle: true, p: [{}] }}
    />,
    <Shape
      key="look-at"
      name="Look at"
      placeholder={{ type: "body", idx: 1 }}
      frame={{ x: "0.5in", y: "1.1in", width: "12.333in", height: "0.4in" }}
      txBody={{ bodyPr: { anchor: "t" }, lstStyle: true, p: [{}] }}
    />,
  ];
}

/**
 * The placeholders of layout `check-tall`: the title (18 pt) and the look-at line (11 pt) stacked
 * in one band 0.53 in tall at the top, so the content area runs from y 56 px to the slide bottom.
 */
export function tallCheckPlaceholders() {
  return [
    <Shape
      key="title"
      name="Title"
      placeholder={{ type: "title" }}
      frame={{ x: "0.5in", y: "0.03in", width: "12.333in", height: "0.3in" }}
      txBody={{ bodyPr: { anchor: "b", tIns: 0, bIns: 0 }, lstStyle: { lvl1pPr: { defRPr: { sz: 1800 } } }, p: [{}] }}
    />,
    <Shape
      key="look-at"
      name="Look at"
      placeholder={{ type: "body", idx: 1 }}
      frame={{ x: "0.5in", y: "0.33in", width: "12.333in", height: "0.2in" }}
      txBody={{ bodyPr: { anchor: "t", tIns: 0, bIns: 0 }, lstStyle: { lvl1pPr: { defRPr: { sz: 1100 } } }, p: [{}] }}
    />,
  ];
}

/**
 * The editor-saved master text styles with the title at 28 pt, left aligned, and the first body
 * level at 14 pt without a bullet; `color` (an RGB hex) colours both on a dark background.
 */
export function checkTextStyles(color?: string): SlideMasterTextStylesProps {
  const fill = color === undefined ? {} : { solidFill: { srgbClr: { val: color } } };
  const base = officeTextStyles as Record<string, Record<string, Record<string, unknown>>>;
  const title = base.titleStyle.lvl1pPr;
  // The look-at line takes no bullet: drop the bullet character and its font.
  const { buChar: _char, buFont: _font, ...body } = base.bodyStyle.lvl1pPr;
  return {
    ...officeTextStyles,
    titleStyle: {
      ...officeTextStyles.titleStyle,
      lvl1pPr: { ...title, algn: "l", defRPr: { ...(title.defRPr as object), sz: 2800, ...fill } },
    },
    bodyStyle: {
      ...officeTextStyles.bodyStyle,
      lvl1pPr: {
        ...body,
        marL: 0,
        indent: 0,
        buNone: true,
        spcBef: { spcPts: { val: 0 } },
        defRPr: { ...(body.defRPr as object), sz: 1400, ...fill },
      },
    },
  } as SlideMasterTextStylesProps;
}
