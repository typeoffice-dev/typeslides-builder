// Wipe: two points brought in one after the other.
import { Animate, Slide, TextBox, Title, Wipe } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Wipe</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }}>First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }}>Second point</TextBox>
      <Animate>
        <Wipe target="first" from="left" />
        <Wipe target="second" start="afterPrevious" from="left" />
      </Animate>
    </Slide>
  );
}
