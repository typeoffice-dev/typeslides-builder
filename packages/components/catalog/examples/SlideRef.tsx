// SlideRef: a pointer to another slide that follows it when slides move.
import { Presentation, Section, Slide, SlideRef, TextBox, Title } from "@typeslides/components";
import { ExampleMaster } from "./_shared/master";

export default (
  <Presentation slideSize={{ width: "33.867cm", height: "19.05cm" }}>
    <ExampleMaster />
    <Section name="Overview">
      <Slide layout="obj" key="overview">
        <Title>Overview</Title>
        <TextBox key="pointer" frame={{ x: "2cm", y: "5cm", width: "20cm", height: "2cm" }}>
          Details on <SlideRef to="details" format="slide {n}, {title}" />
        </TextBox>
      </Slide>
      <Slide layout="obj" key="details">
        <Title>Details</Title>
      </Slide>
    </Section>
  </Presentation>
);
