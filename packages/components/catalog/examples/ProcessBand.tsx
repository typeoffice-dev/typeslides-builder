// ProcessBand: the steps of a process, each set into the next.
import { Slide } from "@typeslides/components";
import { ProcessBand } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="process-band">
      <ProcessBand design="chevron" title="How an order is filled" steps={["Order", "Pick", "Pack", "Ship", "Invoice"]} />
    </Slide>
  );
}
