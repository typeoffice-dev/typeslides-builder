// Footnotes: the numbers and texts of the footnotes on this slide.
import { Footnote, Footnotes, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Footnotes</Title>
      <TextBox key="claim" frame={{ x: "2cm", y: "5cm", width: "20cm", height: "3cm" }}>
        Revenue grew 12%<Footnote>Annual report 2025</Footnote> and costs fell 3%<Footnote>Cost review, March</Footnote>
      </TextBox>
      <Footnotes key="notes" frame={{ x: "2cm", y: "15cm", width: "20cm", height: "2.5cm" }} size="10pt" />
    </Slide>
  );
}
