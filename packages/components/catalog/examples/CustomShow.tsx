// CustomShow: a short show of two of the deck's slides.
import { CustomShow, Presentation, Slide, Title } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Slide layout="obj" key="intro">
      <Title>Introduction</Title>
    </Slide>
    <Slide layout="obj" key="detail">
      <Title>Detail</Title>
    </Slide>
    <Slide layout="obj" key="summary">
      <Title>Summary</Title>
    </Slide>
    <CustomShow name="Short" slides={["intro", "summary"]} />
  </Presentation>
);
