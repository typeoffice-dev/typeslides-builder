// KpiRow: a few headline figures of equal weight.
import { Slide } from "@typeslides/components";
import { KpiRow } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="kpi-row">
      <KpiRow design="tiles" title="The quarter in figures" metrics={[{ label: "Revenue", value: "$12.5M", delta: "+12%" }, { label: "Margin", value: "31%", delta: "+2pt" }, { label: "Customers", value: "1,240", delta: "+85" }, { label: "Churn", value: "3.1%", delta: "-0.4pt" }]} />
    </Slide>
  );
}
