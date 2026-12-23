// FillColor: the fill of a point changes colour, and goes back once the effect has played.
import { Animate, FillColor, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>FillColor</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }} fill="#DCE6F2">First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }} fill="#DCE6F2">Second point</TextBox>
      <Animate>
        <FillColor target="first" color={{ scheme: "accent2" }} rewind />
        <FillColor target="second" color={{ scheme: "accent2" }} rewind />
      </Animate>
    </Slide>
  );
}
