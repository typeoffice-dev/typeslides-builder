// TextBox: text at a frame no placeholder holds.
import { Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>TextBox</Title>
      <TextBox key="note" frame={{ x: "2cm", y: "5cm", width: "14cm", height: "4cm" }} fill={{ scheme: "lt2" }}>
        A note beside the chart.
      </TextBox>
    </Slide>
  );
}
