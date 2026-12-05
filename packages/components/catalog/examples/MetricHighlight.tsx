// MetricHighlight: one figure that carries the slide, and what it means.
import { Slide } from "@typeslides/components";
import { MetricHighlight } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="metric-highlight">
      <MetricHighlight design="focus" title="Retention reached a new high" metric={[{ label: "Customers kept after a year", value: "94%", delta: "+6pt" }]} meaning="Fewer customers leave since support moved in-house" />
    </Slide>
  );
}
