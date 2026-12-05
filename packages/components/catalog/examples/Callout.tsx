// Callout: a remark pointing left at what it is about.
import { Callout, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Callout</Title>
      <Callout key="remark" frame={{ x: "18cm", y: "6cm", width: "8cm", height: "3cm" }} tailSide="left" tailOffset={0.3}>
        The dip is the holiday week
      </Callout>
    </Slide>
  );
}
