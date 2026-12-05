// Animate: the slide's effects, played in the order written.
import { Animate, Fade, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Animate</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }}>First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }}>Second point</TextBox>
      <Animate>
        <Fade target="first" />
        <Fade target="second" start="afterPrevious" />
      </Animate>
    </Slide>
  );
}
