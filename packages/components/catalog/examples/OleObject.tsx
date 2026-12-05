// OleObject: a file another application opens, shown at a frame as its preview picture.
import { OleObject, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>OleObject</Title>
      <OleObject
        key="sheet"
        src="_shared/media/sample.xlsx"
        progId="Excel.Sheet.12"
        preview="_shared/media/sample.png"
        frame={{ x: "2cm", y: "5cm", width: "8cm", height: "6cm" }}
      />
    </Slide>
  );
}
