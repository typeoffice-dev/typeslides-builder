// Variant: elements kept only in some document variants. The axes and their options are the
// deck config's `variants` (.typeslides/config.json), and a Variant names its options by axis:
// `except={{ audience: ["exec"] }}` leaves its children out of the `exec` audience's build.
// An axis with no option named keeps them in every variant.
import { P, Slide, TextBox, Title, Variant } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Variant</Title>
      <Variant except={{ audience: [] }}>
        <TextBox key="detail" frame={{ x: "1.27cm", y: "5cm", width: "20cm", height: "2cm" }}>
          <P>The detail a short version leaves out</P>
        </TextBox>
      </Variant>
    </Slide>
  );
}
