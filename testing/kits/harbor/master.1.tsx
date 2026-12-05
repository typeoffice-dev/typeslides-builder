// The harbor kit's master: a deep blue theme, a title layout and a title and content layout.
import { Layout, Master, Shape, Theme } from "@typeslides/components";

const placeholderColor = { schemeClr: { val: "phClr" as const } };

export function HarborMaster() {
  return (
    <Master id="harbor" key="harbor" textStyles={{ title: { levels: [{ size: "36pt", latin: "+mj-lt" }] } }}>
      <Theme
        name="Harbor"
        themeElements={{
          clrScheme: {
            name: "Harbor",
            dk1: { srgbClr: { val: "102A43" } },
            lt1: { srgbClr: { val: "FFFFFF" } },
            dk2: { srgbClr: { val: "0B3954" } },
            lt2: { srgbClr: { val: "E6F0F7" } },
            accent1: { srgbClr: { val: "087E8B" } },
            accent2: { srgbClr: { val: "FF5A5F" } },
            accent3: { srgbClr: { val: "BFD7EA" } },
            accent4: { srgbClr: { val: "C81D25" } },
            accent5: { srgbClr: { val: "3C8DAD" } },
            accent6: { srgbClr: { val: "F5B700" } },
            hlink: { srgbClr: { val: "087E8B" } },
            folHlink: { srgbClr: { val: "0B3954" } },
          },
          fontScheme: {
            name: "Harbor",
            majorFont: { latin: { typeface: "Calibri Light" }, ea: { typeface: "" }, cs: { typeface: "" } },
            minorFont: { latin: { typeface: "Calibri" }, ea: { typeface: "" }, cs: { typeface: "" } },
          },
          fmtScheme: {
            name: "Harbor",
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
        }}
      />
      <Shape key="title" placeholder={{ type: "title" }}
             frame={{ x: "1.5cm", y: "0.9cm", width: "30.87cm", height: "3cm" }} />
      <Shape key="body" placeholder={{ type: "body", idx: 1 }}
             frame={{ x: "1.5cm", y: "4.4cm", width: "30.87cm", height: "12.4cm" }} />
      <Shape key="date" placeholder={{ type: "dt", idx: 10 }}
             frame={{ x: "1.5cm", y: "17.5cm", width: "7.62cm", height: "1.01cm" }} />
      <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }}
             frame={{ x: "11.22cm", y: "17.5cm", width: "11.43cm", height: "1.01cm" }} />
      <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }}
             frame={{ x: "24.75cm", y: "17.5cm", width: "7.62cm", height: "1.01cm" }} />
      <Layout id="harbor-title" key="harbor-title" name="Harbor title" type="title">
        <Shape key="title" placeholder={{ type: "ctrTitle" }}
               frame={{ x: "2.5cm", y: "6cm", width: "28.87cm", height: "4cm" }} />
        <Shape key="subtitle" placeholder={{ type: "subTitle", idx: 1 }}
               frame={{ x: "2.5cm", y: "10.4cm", width: "28.87cm", height: "2.6cm" }} />
        <Shape key="date" placeholder={{ type: "dt", idx: 10 }} />
        <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }} />
        <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }} />
      </Layout>
      <Layout id="harbor-content" key="harbor-content" name="Harbor title and content" type="obj">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="body" placeholder={{ type: "body", idx: 1 }} />
        <Shape key="date" placeholder={{ type: "dt", idx: 10 }} />
        <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }} />
        <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }} />
      </Layout>
    </Master>
  );
}
