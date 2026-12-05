// Picture: a picture from the deck's files at a frame.
import { Picture, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Picture</Title>
      <Picture key="logo" src="_shared/media/sample.png" descr="A sample picture" frame={{ x: "2cm", y: "5cm", width: "8cm", height: "6cm" }} />
    </Slide>
  );
}
