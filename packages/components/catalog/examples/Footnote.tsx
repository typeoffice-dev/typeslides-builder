// Footnote: a raised number in the text, its source listed at the slide's foot.
import { Footnote, Footnotes, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Footnote</Title>
      <TextBox key="claim" frame={{ x: "2cm", y: "5cm", width: "20cm", height: "2cm" }}>
        Revenue grew 12%<Footnote id="report">Annual report 2025</Footnote>
      </TextBox>
      <Footnotes key="notes" frame={{ x: "2cm", y: "16cm", width: "20cm", height: "1.5cm" }} size="10pt" />
    </Slide>
  );
}
