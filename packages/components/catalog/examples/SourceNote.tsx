// SourceNote: the source line under the evidence.
import { Slide, SourceNote, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>SourceNote</Title>
      <SourceNote key="source" frame={{ x: "1.27cm", y: "16.5cm", width: "20cm", height: "0.8cm" }}>
        Source: internal sales data, 2026
      </SourceNote>
    </Slide>
  );
}
