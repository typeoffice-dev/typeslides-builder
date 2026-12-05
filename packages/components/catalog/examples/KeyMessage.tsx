// KeyMessage: the slide's takeaway in a filled band.
import { R, Slide, Title } from "@typeslides/components";
import { KeyMessage } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>KeyMessage</Title>
      <KeyMessage key="takeaway" design="band" frame={{ x: "1.27cm", y: "14cm", width: "31.33cm", height: "2cm" }}>
        Growth comes from <R bold>new</R> customers
      </KeyMessage>
    </Slide>
  );
}
