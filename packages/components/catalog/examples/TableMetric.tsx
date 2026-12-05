// TableMetric: each row one metric, its values by period.
import { Slide } from "@typeslides/components";
import { TableMetric } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="table-metric">
      <TableMetric design="grid" title="Key metrics by quarter" table={[["Metric", "Q1", "Q2", "Q3", "Q4"], ["Revenue ($M)", "10.1", "11.0", "12.5", "13.2"], ["Margin", "28%", "29%", "31%", "31%"], ["Churn", "3.9%", "3.5%", "3.1%", "3.0%"]]} columns={["11.33cm", "5cm", "5cm", "5cm", "5cm"]} />
    </Slide>
  );
}
