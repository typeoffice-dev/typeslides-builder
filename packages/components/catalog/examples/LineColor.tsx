// LineColor: the outline of the point spoken of changes.
import { Animate, LineColor, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>LineColor</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }} line={{ color: "#7F7F7F", width: "1.5pt" }}>First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }} line={{ color: "#7F7F7F", width: "1.5pt" }}>Second point</TextBox>
      <Animate>
        <LineColor target="first" color={{ scheme: "accent2" }} />
        <LineColor target="second" color={{ scheme: "accent2" }} />
      </Animate>
    </Slide>
  );
}
