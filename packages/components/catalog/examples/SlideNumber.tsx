// SlideNumber: the slide number in the layout's placeholder.
import { Slide, SlideNumber, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>SlideNumber</Title>
      <SlideNumber key="number" />
    </Slide>
  );
}
