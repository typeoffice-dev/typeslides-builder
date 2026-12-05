// ScatterChart: one measure against another.
import { ScatterChart, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>ScatterChart</Title>
      <ScatterChart descr="Cost against volume" key="chart" frame={{ x: "2cm", y: "4.5cm", width: "16cm", height: "11cm" }} categories={[1, 2, 3, 4, 5]} series={[{ name: "Cost", values: [2.1, 3.9, 6.2, 7.8, 10.1] }]} />
    </Slide>
  );
}
