// Split: two points brought in one after the other.
import { Animate, Slide, Split, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Split</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }}>First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }}>Second point</TextBox>
      <Animate>
        <Split target="first" />
        <Split target="second" start="afterPrevious" />
      </Animate>
    </Slide>
  );
}
