// MotionPath: a point moves to the right, another along a curve.
import { Animate, MotionPath, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>MotionPath</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }} fill="#DCE6F2">First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }} fill="#DCE6F2">Second point</TextBox>
      <Animate>
        <MotionPath target="first" path="M 0 0 L 0.25 0 E" />
        <MotionPath target="second" start="afterPrevious" path="M 0 0 C 0.05 -0.1 0.2 -0.1 0.25 0 E" />
      </Animate>
    </Slide>
  );
}
