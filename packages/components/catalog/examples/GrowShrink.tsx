// GrowShrink: a point grows, then another pulses through three sizes.
import { Animate, GrowShrink, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>GrowShrink</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }} fill="#DCE6F2">First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }} fill="#DCE6F2">Second point</TextBox>
      <Animate>
        <GrowShrink target="first" size="120%" />
        <GrowShrink target="second" start="afterPrevious" size={[{ at: "0%", size: "100%" }, { at: "50%", size: "115%" }, { at: "100%", size: "100%" }]} />
      </Animate>
    </Slide>
  );
}
