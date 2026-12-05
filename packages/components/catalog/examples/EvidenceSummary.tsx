// EvidenceSummary: one large chart and the conclusion drawn from it.
import { BarChart, Slide } from "@typeslides/components";
import { EvidenceSummary } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="evidence-summary">
      <EvidenceSummary design="split" title="Growth comes from new customers" summary="New customers brought two thirds of the growth">
        <BarChart descr="New and existing customers by quarter" categories={["Q1", "Q2", "Q3"]} series={[{ name: "New", values: [4, 6, 9] }, { name: "Existing", values: [8, 8, 9] }]} />
      </EvidenceSummary>
    </Slide>
  );
}
