// Shape: a preset shape with its fill, outline and text.
import { Shape, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Shape</Title>
      <Shape
        key="arrow"
        geometry={{ preset: "rightArrow", adjust: { adj1: 60000 } }}
        fill={{ scheme: "accent1" }}
        line="none"
        descr="A right arrow"
        frame={{ x: "3cm", y: "6cm", width: "10cm", height: "4cm" }}
      />
    </Slide>
  );
}
