// TableComparison: the subjects as columns, the criteria as rows.
import { Slide } from "@typeslides/components";
import { TableComparison } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="table-comparison">
      <TableComparison design="grid" title="Three vendors compared" table={[["Criterion", "Vendor A", "Vendor B", "Vendor C"], ["Price a seat", "$12", "$9", "$15"], ["Setup time", "2 weeks", "6 weeks", "1 week"], ["Support hours", "24/7", "Office hours", "24/7"]]} columns={["10.33cm", "7cm", "7cm", "7cm"]} />
    </Slide>
  );
}
