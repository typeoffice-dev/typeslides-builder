// The default master on a 4:3 slide (25.4 cm by 19.05 cm): the slide layouts of the new deck's
// master, their frames narrowed to the slide.
import { Layout, Master, Shape, Theme } from "@typeslides/components";
import { defaultOtherStyles, defaultTextStyles, defaultTheme } from "./theme";

const title = { x: "0.95cm", y: "0.76cm", width: "23.5cm", height: "3.18cm" } as const;
const body = { x: "0.95cm", y: "4.45cm", width: "23.5cm", height: "12.6cm" } as const;
const left = { x: "0.95cm", y: "4.45cm", width: "11.55cm", height: "12.6cm" } as const;
const right = { x: "12.9cm", y: "4.45cm", width: "11.55cm", height: "12.6cm" } as const;

export function DefaultMaster() {
  return (
    <Master id="default" textStyles={defaultTextStyles} txStyles={defaultOtherStyles}>
      <Theme {...defaultTheme} />
      <Shape key="title" placeholder={{ type: "title" }} frame={title} />
      <Shape key="body" placeholder={{ type: "body", idx: 1 }} frame={body} />
      <Shape key="date" placeholder={{ type: "dt", idx: 10 }}
             frame={{ x: "0.95cm", y: "17.66cm", width: "5.71cm", height: "1.01cm" }} />
      <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }}
             frame={{ x: "8.42cm", y: "17.66cm", width: "8.57cm", height: "1.01cm" }} />
      <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }}
             frame={{ x: "18.73cm", y: "17.66cm", width: "5.71cm", height: "1.01cm" }} />
      <Layout id="title" name="Title Slide" type="title">
        <Shape key="title" placeholder={{ type: "ctrTitle" }}
               frame={{ x: "3.17cm", y: "5.9cm", width: "19.05cm", height: "4.06cm" }} />
        <Shape key="subtitle" placeholder={{ type: "subTitle", idx: 1 }}
               frame={{ x: "3.17cm", y: "10.3cm", width: "19.05cm", height: "2.8cm" }} />
      </Layout>
      <Layout id="obj" name="Title and Content" type="obj">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="body" placeholder={{ type: "body", idx: 1 }} />
        <Shape key="date" placeholder={{ type: "dt", idx: 10 }} />
        <Shape key="footer" placeholder={{ type: "ftr", idx: 11 }} />
        <Shape key="number" placeholder={{ type: "sldNum", idx: 12 }} />
      </Layout>
      <Layout id="twoObj" name="Two Content" type="twoObj">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="left" placeholder={{ type: "body", idx: 1 }} frame={left} />
        <Shape key="right" placeholder={{ type: "body", idx: 2 }} frame={right} />
      </Layout>
      <Layout id="secHead" name="Section Header" type="secHead">
        <Shape key="title" placeholder={{ type: "title" }}
               frame={{ x: "1.72cm", y: "4.75cm", width: "21.9cm", height: "7.9cm" }} />
        <Shape key="body" placeholder={{ type: "body", idx: 1 }}
               frame={{ x: "1.72cm", y: "12.7cm", width: "21.9cm", height: "4.2cm" }} />
      </Layout>
      <Layout id="titleOnly" name="Title Only" type="titleOnly">
        <Shape key="title" placeholder={{ type: "title" }} />
      </Layout>
      <Layout id="blank" name="Blank" type="blank" />
      <Layout id="picTx" name="Picture with Caption" type="picTx">
        <Shape key="title" placeholder={{ type: "title" }} frame={right} />
        <Shape key="picture" placeholder={{ type: "pic", idx: 1 }} frame={left} />
      </Layout>
    </Master>
  );
}
