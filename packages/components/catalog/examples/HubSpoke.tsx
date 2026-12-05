// HubSpoke: one subject and the factors around it.
import { HubSpoke, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>HubSpoke</Title>
      <HubSpoke key="factors" position="absolute" inset="4.5cm auto auto 11cm" radius="4.5cm" center="Growth" items={["Price", "Reach", "Product", "Service", "Brand"]} />
    </Slide>
  );
}
