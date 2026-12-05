// ChevronSteps: four steps in order, each set into the next.
import { ChevronSteps, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>ChevronSteps</Title>
      <ChevronSteps key="steps" position="absolute" inset="6cm auto auto 2cm" width="29cm" stepHeight="2cm" items={["Plan", "Build", "Ship", "Learn"]} />
    </Slide>
  );
}
