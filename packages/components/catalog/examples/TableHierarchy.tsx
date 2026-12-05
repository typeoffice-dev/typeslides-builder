// TableHierarchy: rows indented by their level.
import { Slide } from "@typeslides/components";
import { TableHierarchy } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="table-hierarchy">
      <TableHierarchy design="grid" title="Costs by department" table={[["Department", "Cost ($K)"], ["Operations", "840"], ["Warehouse", "510"], ["Delivery", "330"], ["Sales", "420"]]} columns={["21.33cm", "10cm"]} levels={[0, 0, 1, 1, 0]} />
    </Slide>
  );
}
