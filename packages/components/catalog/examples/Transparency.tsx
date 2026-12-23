// Transparency: the first point steps back while the second is spoken of.
import { Animate, Slide, TextBox, Title, Transparency } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Transparency</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }} fill="#DCE6F2">First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }} fill="#DCE6F2">Second point</TextBox>
      <Animate>
        <Transparency target="first" amount="70%" />
      </Animate>
    </Slide>
  );
}
