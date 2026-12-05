// TaperedStack: levels from few at the top to many at the base.
import { Slide, TaperedStack, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>TaperedStack</Title>
      <TaperedStack key="levels" position="absolute" inset="4.5cm auto auto 9cm" width="16cm" layerHeight="2.5cm" items={["Vision", "Strategy", "Plans", "Tasks"]} />
    </Slide>
  );
}
