// Subtitle: the line under the title of a title slide.
import { CenteredTitle, Slide, Subtitle } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="title" key="example">
      <CenteredTitle>Product launch</CenteredTitle>
      <Subtitle>What changes for customers</Subtitle>
    </Slide>
  );
}
