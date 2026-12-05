// Br: a line break inside one paragraph.
import { Br, P, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Br</Title>
      <TextBox key="text" frame={{ x: "2cm", y: "5cm", width: "14cm", height: "4cm" }}>
        <P>First line<Br />second line of the same paragraph</P>
      </TextBox>
    </Slide>
  );
}
