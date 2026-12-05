// R: runs with their own bold, color and size.
import { P, R, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>R</Title>
      <TextBox key="text" frame={{ x: "2cm", y: "5cm", width: "14cm", height: "4cm" }}>
        <P>
          Revenue <R bold color={{ scheme: "accent1" }}>grew 12%</R> in <R size="24pt">Q3</R>
        </P>
      </TextBox>
    </Slide>
  );
}
