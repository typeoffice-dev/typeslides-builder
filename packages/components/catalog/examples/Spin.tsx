// Spin: a point turns by a quarter and back.
import { Animate, Slide, Spin, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Spin</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }} fill="#DCE6F2">First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }} fill="#DCE6F2">Second point</TextBox>
      <Animate>
        <Spin target="first" by="90deg" autoReverse />
        <Spin target="second" start="withPrevious" by="-90deg" autoReverse />
      </Animate>
    </Slide>
  );
}
