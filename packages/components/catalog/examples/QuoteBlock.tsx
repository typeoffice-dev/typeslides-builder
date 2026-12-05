// QuoteBlock: a quote and its source.
import { QuoteBlock, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>QuoteBlock</Title>
      <QuoteBlock key="quote" position="absolute" inset="5cm auto auto 3cm" width="27cm" source="A customer, 2026">
        It just works, every time we open it.
      </QuoteBlock>
    </Slide>
  );
}
