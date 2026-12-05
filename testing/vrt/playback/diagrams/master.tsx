import { Layout, Master, Theme } from "@typeslides/components";

const rgb = (val: string) => ({ srgbClr: { val } });
const phClr = { schemeClr: { val: "phClr" as const } };

export function ProbeMaster() {
  return (
    <Master id="probe">
      <Theme
        name="Probe"
        themeElements={{
          clrScheme: {
            name: "Probe",
            dk1: rgb("000000"), lt1: rgb("FFFFFF"), dk2: rgb("44546A"), lt2: rgb("E7E6E6"),
            accent1: rgb("4472C4"), accent2: rgb("ED7D31"), accent3: rgb("A5A5A5"),
            accent4: rgb("FFC000"), accent5: rgb("5B9BD5"), accent6: rgb("70AD47"),
            hlink: rgb("0563C1"), folHlink: rgb("954F72"),
          },
          fontScheme: {
            name: "Probe",
            majorFont: { latin: { typeface: "Calibri Light" }, ea: { typeface: "" }, cs: { typeface: "" } },
            minorFont: { latin: { typeface: "Calibri" }, ea: { typeface: "" }, cs: { typeface: "" } },
          },
          fmtScheme: {
            name: "Probe",
            fillStyleLst: { solidFill: [phClr, phClr, phClr] },
            lnStyleLst: {
              ln: [
                { w: "0.5pt", solidFill: phClr },
                { w: "1pt", solidFill: phClr },
                { w: "1.5pt", solidFill: phClr },
              ],
            },
            effectStyleLst: { effectStyle: [{ effectLst: true }, { effectLst: true }, { effectLst: true }] },
            bgFillStyleLst: { solidFill: [phClr, phClr, phClr] },
          },
        }}
      />
      <Layout id="blank" name="Blank" type="blank" />
    </Master>
  );
}
