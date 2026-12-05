// TableRecord: each row one subject and its attributes.
import { Slide } from "@typeslides/components";
import { TableRecord } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="table-record">
      <TableRecord design="grid" title="Open projects" table={[["Project", "Owner", "Due", "Status"], ["Checkout redesign", "Kim", "Nov 2026", "On track"], ["Warehouse move", "Lee", "Jan 2027", "At risk"], ["Support portal", "Park", "Dec 2026", "On track"]]} columns={["10cm", "8cm", "6.33cm", "7cm"]} />
    </Slide>
  );
}
