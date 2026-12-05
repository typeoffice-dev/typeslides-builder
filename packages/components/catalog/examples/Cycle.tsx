// Cycle: four stages that repeat.
import { Cycle, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Cycle</Title>
      <Cycle key="loop" position="absolute" inset="4.5cm auto auto 11cm" diameter="9cm" items={["Plan", "Do", "Check", "Act"]} />
    </Slide>
  );
}
