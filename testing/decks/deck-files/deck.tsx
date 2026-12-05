// A deck carrying the presentation's smart tags (`p:smartTags`, a binary deck file holding a
// SmartTagStore11Container without its record header: one smart tag of type
// urn:schemas-microsoft-com:office:smarttags#date, which the shape's run names by `smtId`) and theme
// variants (`thm15:themeVariantLst`), written as the theme variant manager PowerPoint's own themes
// (`Office Themes/*.thmx`) relate from the package root, each variant naming a theme manager deck
// file. testing/powerpoint-probes/deck-files has PowerPoint open and save it; the PowerPoint open
// check opens its export.
import { Layout, Master, Presentation, Shape, Slide, Theme, Title } from "@typeslides/components";
import type { OfficeStyleSheetProps } from "@typeslides/components";
import { ThemeVariantList } from "@typeslides/components/primitives/theme";

const placeholderColor = { schemeClr: { val: "phClr" as const } };

const theme: OfficeStyleSheetProps = {
  name: "Office Theme",
  themeElements: {
    clrScheme: {
      name: "Office",
      dk1: { srgbClr: { val: "000000" } },
      lt1: { srgbClr: { val: "FFFFFF" } },
      dk2: { srgbClr: { val: "44546A" } },
      lt2: { srgbClr: { val: "E7E6E6" } },
      accent1: { srgbClr: { val: "4472C4" } },
      accent2: { srgbClr: { val: "ED7D31" } },
      accent3: { srgbClr: { val: "A5A5A5" } },
      accent4: { srgbClr: { val: "FFC000" } },
      accent5: { srgbClr: { val: "5B9BD5" } },
      accent6: { srgbClr: { val: "70AD47" } },
      hlink: { srgbClr: { val: "0563C1" } },
      folHlink: { srgbClr: { val: "954F72" } },
    },
    fontScheme: {
      name: "Office",
      majorFont: { latin: { typeface: "Calibri Light" }, ea: { typeface: "" }, cs: { typeface: "" } },
      minorFont: { latin: { typeface: "Calibri" }, ea: { typeface: "" }, cs: { typeface: "" } },
    },
    fmtScheme: {
      name: "Office",
      fillStyleLst: { solidFill: [placeholderColor, placeholderColor, placeholderColor] },
      lnStyleLst: {
        ln: [
          { w: "0.5pt", solidFill: placeholderColor },
          { w: "1pt", solidFill: placeholderColor },
          { w: "1.5pt", solidFill: placeholderColor },
        ],
      },
      effectStyleLst: { effectStyle: [{ effectLst: true }, { effectLst: true }, { effectLst: true }] },
      bgFillStyleLst: { solidFill: [placeholderColor, placeholderColor, placeholderColor] },
    },
  },
};

/** Two of Wisp's variants as PowerPoint's Office Themes/Wisp.thmx names them, each pointing at a theme manager file. */
const variants = [
  { name: "Wisp", vid: "{24B1A44C-C006-48B2-A4D7-E5549B3D8CD4}", cx: 12192000, cy: 6858000, rId: "theme/themeManager1.xml" },
  { name: "Wisp", vid: "{54F6613E-5ED7-40ED-90A8-F639BE712C0E}", cx: 12192000, cy: 6858000, rId: "theme/themeManager2.xml" },
];

export default (
  <Presentation slideSize={{ width: "12192000emu", height: "6858000emu" }} smartTags={{ rId: "smartTags/smartTags1.bin" }}>
    <Master id="plain">
      <Theme {...theme} />
      <Shape key="title" placeholder={{ type: "title" }}
             frame={{ x: "457200emu", y: "274320emu", width: "11277600emu", height: "1143000emu" }} />
      <Layout id="title-only" name="Title Only" type="titleOnly">
        <Shape key="title" placeholder={{ type: "title" }} />
      </Layout>
    </Master>
    <ThemeVariantList themeVariant={variants} />
    <Slide layout="title-only" key="deck-files">
      <Title>Smart tags and theme variants</Title>
      <Shape
        name="Variant"
        frame={{ x: "914400emu", y: "1828800emu", width: "2743200emu", height: "914400emu" }}
        geometry="rect"
        fill="#4472C4"
        txBody={{ bodyPr: true, lstStyle: true, p: [{ r: [{ rPr: { lang: "en-US", smtId: 1 }, t: "October 16" }] }] }}
      />
    </Slide>
  </Presentation>
);
