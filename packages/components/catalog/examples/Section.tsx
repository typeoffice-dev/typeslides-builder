// Section: slides in two named parts.
import { Presentation, Section, Slide, Title } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Section name="Introduction">
      <Slide layout="obj" key="intro">
        <Title>Introduction</Title>
      </Slide>
    </Section>
    <Section name="Results">
      <Slide layout="obj" key="results">
        <Title>Results</Title>
      </Slide>
    </Section>
  </Presentation>
);
