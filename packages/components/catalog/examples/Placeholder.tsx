// Placeholder: the body placeholder of the layout, holding paragraphs.
import { P, Placeholder, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Placeholder</Title>
      <Placeholder key="body" type="body" idx={1}>
        <P>Revenue grew 12%</P>
        <P level={1}>New customers in two regions</P>
      </Placeholder>
    </Slide>
  );
}
