// TwoOptions: two choices of equal weight side by side.
import { Slide } from "@typeslides/components";
import { TwoOptions } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="twoObj" key="two-options">
      <TwoOptions design="columns" title="Build or buy" left={["Build", { text: "Own the roadmap", items: ["Nine months to launch"] }]} right={["Buy", { text: "Launch this quarter", items: ["Licence costs rise each year"] }]} />
    </Slide>
  );
}
