// Hierarchy: a team and who reports to whom.
import { Hierarchy, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Hierarchy</Title>
      <Hierarchy
        key="org"
        position="absolute"
        inset="4.5cm auto auto 6cm"
        width="22cm"
        items={[{ text: "CEO", items: [{ text: "CTO", items: ["Platform", "Apps"] }, "CFO"] }]}
      />
    </Slide>
  );
}
