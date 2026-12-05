// Layout: a slide layout and the placeholders it takes from its master.
import { Layout, Master, Presentation, Shape, Slide, Theme, Title } from "@typeslides/components";
import { exampleTheme } from "./_shared/theme";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <Master id="plain">
      <Theme {...exampleTheme} />
      <Shape key="title" placeholder={{ type: "title" }} frame={{ x: "1.27cm", y: "0.76cm", width: "31.33cm", height: "3.18cm" }} />
      <Shape key="body" placeholder={{ type: "body", idx: 1 }} frame={{ x: "1.27cm", y: "4.45cm", width: "31.33cm", height: "12.6cm" }} />
      <Layout id="content" name="Title and Content" type="obj">
        <Shape key="title" placeholder={{ type: "title" }} />
        <Shape key="body" placeholder={{ type: "body", idx: 1 }} />
      </Layout>
    </Master>
    <Slide layout="content" key="first">
      <Title>On the master's layout</Title>
    </Slide>
  </Presentation>
);
