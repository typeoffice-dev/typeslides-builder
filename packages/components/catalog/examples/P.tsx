// P: paragraphs with their level and alignment.
import { P, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>P</Title>
      <TextBox key="text" frame={{ x: "2cm", y: "5cm", width: "14cm", height: "4cm" }}>
        <P align="ctr">A centred paragraph</P>
        <P level={1}>A paragraph one level down</P>
      </TextBox>
    </Slide>
  );
}
