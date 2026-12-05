// Quadrant: options placed by effort and impact.
import { Quadrant, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Quadrant</Title>
      <Quadrant
        key="options"
        position="absolute"
        inset="4.5cm auto auto 6cm"
        width="20cm"
        height="12cm"
        xAxis="Effort"
        yAxis="Impact"
        items={["Quick wins", "Big bets", "Fill-ins", "Money pits"]}
      />
    </Slide>
  );
}
