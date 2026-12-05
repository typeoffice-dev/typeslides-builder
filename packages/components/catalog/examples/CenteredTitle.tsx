// CenteredTitle: the title of a title slide, with its subtitle.
import { CenteredTitle, Slide, Subtitle } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="title" key="example">
      <CenteredTitle>Quarterly review</CenteredTitle>
      <Subtitle>October 2026</Subtitle>
    </Slide>
  );
}
