// LineChart: a trend over months.
import { LineChart, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>LineChart</Title>
      <LineChart descr="Monthly visits" key="chart" frame={{ x: "2cm", y: "4.5cm", width: "16cm", height: "11cm" }} categories={["Jan", "Feb", "Mar", "Apr"]} series={[{ name: "Visits", values: [120, 135, 160, 158] }]} />
    </Slide>
  );
}
