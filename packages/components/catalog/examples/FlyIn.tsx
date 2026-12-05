// FlyIn: two points brought in one after the other.
import { Animate, FlyIn, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>FlyIn</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }}>First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }}>Second point</TextBox>
      <Animate>
        <FlyIn target="first" from="left" />
        <FlyIn target="second" start="afterPrevious" from="left" />
      </Animate>
    </Slide>
  );
}
