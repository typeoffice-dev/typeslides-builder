// Agenda: the deck's sections, the current one in bold, with their first slide numbers.
import { Agenda, Presentation, Section, Slide, Title } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Section name="Introduction">
      <Slide layout="obj" key="contents">
        <Title>Contents</Title>
        <Agenda key="agenda" frame={{ x: "2cm", y: "5cm", width: "14cm", height: "4cm" }} numbered pageNumbers />
      </Slide>
    </Section>
    <Section name="Results">
      <Slide layout="obj" key="results">
        <Title>Results</Title>
      </Slide>
    </Section>
  </Presentation>
);
