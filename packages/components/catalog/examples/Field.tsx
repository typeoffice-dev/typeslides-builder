// Field: the slide number inside other text.
import { Field, P, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Field</Title>
      <TextBox key="text" frame={{ x: "2cm", y: "5cm", width: "14cm", height: "4cm" }}>
        <P>This is slide <Field id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum">‹#›</Field></P>
      </TextBox>
    </Slide>
  );
}
