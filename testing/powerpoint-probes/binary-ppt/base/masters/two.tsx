import { Layout, Master, Shape, Theme } from "@typeslides/components";
import { corporateTheme } from "../theme";


export function MasterOf({ id, mark }: { id: string; mark: string }) {
  return (
    <Master id={id} textStyles={{ title: { levels: [{ size: "40pt", latin: "+mj-lt" }] } }}>
      <Theme {...corporateTheme} name={`Theme ${mark}`} />
      <Shape key="mark" frame={{ x: "28cm", y: "0.2cm", width: "5cm", height: "0.5cm" }} geometry="rect" fill={{ scheme: mark === "A" ? "accent1" : "accent2" }} descr={`mark ${mark}`} />
      <Shape key="title" placeholder={{ type: "title" }} frame={{ x: "1.27cm", y: "0.76cm", width: "26cm", height: "3.18cm" }} />
      <Shape key="body" placeholder={{ type: "body", idx: 1 }} frame={{ x: "1.27cm", y: "4.45cm", width: "31.33cm", height: "12.6cm" }} />
      <Shape key="date" placeholder={{ type: "dt", idx: 10 }} frame={{ x: "1.27cm", y: "17.66cm", width: "7.62cm", height: "1.01cm" }} />
      <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }} frame={{ x: "11.22cm", y: "17.66cm", width: "11.43cm", height: "1.01cm" }} />
      <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }} frame={{ x: "24.98cm", y: "17.66cm", width: "7.62cm", height: "1.01cm" }} />
      <Layout id={`${id}-content`} name={`Content ${mark}`} type="obj">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="body" placeholder={{ type: "body", idx: 1 }} />
        <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }} />
      </Layout>
      <Layout id={`${id}-only`} name={`Title Only ${mark}`} type="titleOnly">
        <Shape key="title" placeholder={{ type: "title" }} frame={{ x: "3cm", y: "2cm", width: "20cm", height: "3cm" }} />
        <Shape key="bar" frame={{ x: "0cm", y: "18cm", width: "10cm", height: "0.5cm" }} geometry="rect" fill={{ scheme: "accent4" }} descr={`bar ${mark}`} />
      </Layout>
    </Master>
  );
}
