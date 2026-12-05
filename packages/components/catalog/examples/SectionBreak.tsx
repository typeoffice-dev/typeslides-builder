// SectionBreak: the name of the part that starts here.
import { Slide } from "@typeslides/components";
import { SectionBreak } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="secHead" key="section-break">
      <SectionBreak design="heading" title="What changed" subtitle="Three shifts in how customers buy" />
    </Slide>
  );
}
