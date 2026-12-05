// HubFactors: one subject and what drives it.
import { Slide } from "@typeslides/components";
import { HubFactors } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="hub-factors">
      <HubFactors design="hub" title="What drives retention" center="Retention" factors={["Support", "Price", "Product", "Onboarding", "Community"]} />
    </Slide>
  );
}
