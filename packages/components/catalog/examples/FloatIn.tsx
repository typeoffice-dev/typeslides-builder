// FloatIn: two points brought in one after the other.
import { Animate, FloatIn, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>FloatIn</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }}>First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }}>Second point</TextBox>
      <Animate>
        <FloatIn target="first" />
        <FloatIn target="second" start="afterPrevious" />
      </Animate>
    </Slide>
  );
}
