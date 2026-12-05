// ProcessSteps: four steps in order, drawn as chevrons each set into the next.
import { Slide, Title } from "@typeslides/components";
import { ProcessSteps } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>ProcessSteps</Title>
      <ProcessSteps key="steps" design="chevron" position="absolute" inset="6cm auto auto 2cm" width="29cm" stepHeight="2cm" items={["Plan", "Build", "Ship", "Learn"]} />
    </Slide>
  );
}
