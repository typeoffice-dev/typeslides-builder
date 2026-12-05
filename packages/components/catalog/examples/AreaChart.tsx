// AreaChart: how two parts add up over time.
import { AreaChart, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>AreaChart</Title>
      <AreaChart descr="Sales by region over three years" key="chart" frame={{ x: "2cm", y: "4.5cm", width: "16cm", height: "11cm" }} grouping="stacked" categories={["2023", "2024", "2025"]} series={[{ name: "Home", values: [5, 7, 9] }, { name: "Abroad", values: [2, 3, 5] }]} />
    </Slide>
  );
}
