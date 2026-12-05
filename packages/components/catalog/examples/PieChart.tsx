// PieChart: shares of one whole, as a doughnut.
import { PieChart, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>PieChart</Title>
      <PieChart descr="Home and abroad share of sales" key="chart" frame={{ x: "2cm", y: "4.5cm", width: "16cm", height: "11cm" }} doughnut categories={["Home", "Abroad"]} series={[{ name: "Share", values: [64, 36] }]} />
    </Slide>
  );
}
