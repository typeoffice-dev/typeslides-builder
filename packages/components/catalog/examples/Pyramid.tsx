// Pyramid: levels from few at the top to many at the base.
import { Slide, Title } from "@typeslides/components";
import { Pyramid } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Pyramid</Title>
      <Pyramid key="levels" design="tapered" position="absolute" inset="4.5cm auto auto 9cm" width="16cm" layerHeight="2.5cm" items={["Vision", "Strategy", "Plans", "Tasks"]} />
    </Slide>
  );
}
