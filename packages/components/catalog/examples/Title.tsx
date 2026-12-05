// Title: the slide's title in its layout's title placeholder.
import { Placeholder, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Title</Title>
      <Placeholder key="body" type="body" idx={1}>The title above takes its frame from the layout.</Placeholder>
    </Slide>
  );
}
