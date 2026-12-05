// Lanes: who does what in each quarter.
import { Lanes, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Lanes</Title>
      <Lanes
        key="plan"
        position="absolute"
        inset="4.5cm auto auto 1.27cm"
        width="31cm"
        height="8cm"
        lanes={["Product", "Sales"]}
        steps={["Q1", "Q2", "Q3"]}
        items={[{ lane: "Product", step: 0, text: "Spec" }, { lane: "Product", step: 1, text: "Build" }, { lane: "Sales", step: 2, text: "Launch" }]}
      />
    </Slide>
  );
}
