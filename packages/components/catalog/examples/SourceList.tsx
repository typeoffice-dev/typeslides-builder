// SourceList: every footnote of the deck on a sources slide.
import { Footnote, Presentation, Section, Slide, SourceList, TextBox, Title } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Section name="Results">
      <Slide layout="obj" key="results">
        <Title>Results</Title>
        <TextBox key="claim" frame={{ x: "2cm", y: "5cm", width: "20cm", height: "2cm" }}>
          Revenue grew 12%<Footnote>Annual report 2025</Footnote>
        </TextBox>
      </Slide>
      <Slide layout="obj" key="sources">
        <Title>Sources</Title>
        <SourceList key="list" title="Sources" frame={{ x: "2cm", y: "5cm", width: "20cm", height: "6cm" }} />
      </Slide>
    </Section>
  </Presentation>
);
