// Presentation: a deck of a master and two slides in a section.
import { Presentation, Section, Slide, Title } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Section name="Results">
      <Slide layout="obj" key="first">
        <Title>First slide</Title>
      </Slide>
      <Slide layout="obj" key="second">
        <Title>Second slide</Title>
      </Slide>
    </Section>
  </Presentation>
);
