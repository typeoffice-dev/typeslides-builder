// TakeawayBand: the slide's takeaway in a filled band.
import { R, Slide, TakeawayBand, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>TakeawayBand</Title>
      <TakeawayBand key="takeaway" frame={{ x: "1.27cm", y: "14cm", width: "31.33cm", height: "2cm" }}>
        Growth comes from <R bold>new</R> customers
      </TakeawayBand>
    </Slide>
  );
}
