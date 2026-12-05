// Venn: what two skills share.
import { Slide, Title, Venn } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Venn</Title>
      <Venn key="skills" position="absolute" inset="5cm auto auto 9cm" size="9cm" shared="Product" items={["Design", "Engineering"]} />
    </Slide>
  );
}
