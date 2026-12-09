// PresentationProperties: the show loops a custom show without narrations.
import { CustomShow, Presentation, PresentationProperties, Slide, Title } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Slide layout="obj" key="cover">
      <Title>Cover</Title>
    </Slide>
    <Slide layout="obj" key="results">
      <Title>Results</Title>
    </Slide>
    <CustomShow name="Summary" slides={["results"]} />
    <PresentationProperties showPr={{ loop: true, present: true, custShow: { id: 0 } }} />
  </Presentation>
);
