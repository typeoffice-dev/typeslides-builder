// QuoteSlide: words someone said, and who said them.
import { Slide } from "@typeslides/components";
import { QuoteSlide } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="blank" key="quote">
      <QuoteSlide design="block" quote="We stopped losing orders the week it went live." source="A customer, October 2026" />
    </Slide>
  );
}
