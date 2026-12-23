// FontColor: the text of a point changes colour word by word.
import { Animate, FontColor, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>FontColor</Title>
      <TextBox key="first" frame={{ x: "2cm", y: "5cm", width: "12cm", height: "2cm" }}>First point</TextBox>
      <TextBox key="second" frame={{ x: "2cm", y: "8cm", width: "12cm", height: "2cm" }}>Second point</TextBox>
      <Animate>
        <FontColor target="first" color="#C00000" build="word" gap="20%" />
        <FontColor target="second" color="#C00000" />
      </Animate>
    </Slide>
  );
}
