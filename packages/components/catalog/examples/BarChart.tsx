// BarChart: two series over four quarters, values shown.
import { BarChart, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>BarChart</Title>
      <BarChart descr="Revenue by product, four quarters"
        key="chart"
        frame={{ x: "2cm", y: "4.5cm", width: "16cm", height: "11cm" }}
        title="Revenue by product"
        categories={["Q1", "Q2", "Q3", "Q4"]}
        series={[{ name: "A", values: [12, 15, 18, 21] }, { name: "B", values: [8, 9.5, 11, 10] }]}
        dataLabels
      />
    </Slide>
  );
}
