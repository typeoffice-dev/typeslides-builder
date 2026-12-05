// The table styles the slides of section tables name, as `ppt/tableStyles.xml` lists them.
import type { TableStyleProps } from "@typeslides/components";

export const tableStyles: TableStyleProps[] = [
  {
    styleId: "{11111111-2222-3333-4444-555555555555}",
    styleName: "Snapshot banded",
    wholeTbl: {
      tcStyle: {
        fill: { solidFill: { srgbClr: { val: "FFFFFF" } } },
        tcBdr: {
          insideH: { ln: { solidFill: { srgbClr: { val: "B4C7E7" } }, w: 6350 } },
          insideV: { ln: { solidFill: { srgbClr: { val: "B4C7E7" } }, w: 6350 } },
          left: { ln: { solidFill: { srgbClr: { val: "2F5597" } }, w: 12700 } },
          right: { ln: { solidFill: { srgbClr: { val: "2F5597" } }, w: 12700 } },
        },
      },
      tcTxStyle: { srgbClr: { val: "1F3864" } },
    },
    band1H: { tcStyle: { fill: { solidFill: { srgbClr: { val: "D9E2F3" } } } } },
    band2H: { tcStyle: { fill: { solidFill: { srgbClr: { val: "EDF2FA" } } } } },
    firstRow: {
      tcStyle: { fill: { solidFill: { srgbClr: { val: "4472C4" } } } },
      tcTxStyle: { b: "on", srgbClr: { val: "FFFFFF" } },
    },
    lastCol: {
      tcStyle: { fill: { solidFill: { srgbClr: { val: "FBE5D6" } } } },
      tcTxStyle: { b: "on", i: "on", srgbClr: { val: "C00000" } },
    },
  },
  {
    styleId: "{66666666-7777-8888-9999-000000000000}",
    styleName: "Snapshot bevelled",
    wholeTbl: {
      tcStyle: {
        cell3D: {
          bevel: { h: 76200, prst: "circle", w: 76200 },
          lightRig: { dir: "t", rig: "threePt" },
          prstMaterial: "plastic",
        },
        fill: { solidFill: { srgbClr: { val: "D9E2F3" } } },
        tcBdr: {
          insideH: { ln: { solidFill: { srgbClr: { val: "B4C7E7" } }, w: 6350 } },
          insideV: { ln: { solidFill: { srgbClr: { val: "B4C7E7" } }, w: 6350 } },
        },
      },
    },
    firstRow: {
      tcStyle: {
        cell3D: {
          bevel: { h: 152400, prst: "relaxedInset", w: 152400 },
          lightRig: { dir: "tl", rig: "harsh" },
          prstMaterial: "metal",
        },
        fill: { solidFill: { srgbClr: { val: "4472C4" } } },
      },
    },
    lastCol: { tcStyle: { fill: { solidFill: { srgbClr: { val: "FBE5D6" } } } } },
  },
];
