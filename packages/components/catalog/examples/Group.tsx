// Group: two shapes moved and sized as one.
import { Group, Shape, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Group</Title>
      <Group key="pair" frame={{ x: "3cm", y: "5cm", width: "12cm", height: "4cm" }}>
        <Shape key="a" geometry="ellipse" fill={{ scheme: "accent1" }} descr="First circle" frame={{ x: "3cm", y: "5cm", width: "4cm", height: "4cm" }} />
        <Shape key="b" geometry="ellipse" fill={{ scheme: "accent2" }} descr="Second circle" frame={{ x: "11cm", y: "5cm", width: "4cm", height: "4cm" }} />
      </Group>
    </Slide>
  );
}
