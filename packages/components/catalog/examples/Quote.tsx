// Quote: a quote and its source.
import { Slide, Title } from "@typeslides/components";
import { Quote } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Quote</Title>
      <Quote key="quote" design="block" position="absolute" inset="5cm auto auto 3cm" width="27cm" source="A customer, 2026">
        It just works, every time we open it.
      </Quote>
    </Slide>
  );
}
