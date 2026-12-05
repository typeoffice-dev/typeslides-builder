// DateTime: the date in the layout's date placeholder, kept current by PowerPoint.
import { DateTime, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>DateTime</Title>
      <DateTime key="date" format="datetime4" />
    </Slide>
  );
}
