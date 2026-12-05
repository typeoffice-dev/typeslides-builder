// RadarChart: two products scored on four measures.
import { RadarChart, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>RadarChart</Title>
      <RadarChart descr="Four qualities of option A" key="chart" frame={{ x: "2cm", y: "4.5cm", width: "16cm", height: "11cm" }} categories={["Speed", "Cost", "Quality", "Support"]} series={[{ name: "A", values: [4, 3, 5, 2] }, { name: "B", values: [3, 4, 3, 4] }]} />
    </Slide>
  );
}
