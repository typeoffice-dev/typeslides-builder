// Slide: one slide on the layout it names.
import { P, Placeholder, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Slide</Title>
      <Placeholder key="body" type="body" idx={1}>
        <P>The layout's placeholders give the slide its frames.</P>
      </Placeholder>
    </Slide>
  );
}
