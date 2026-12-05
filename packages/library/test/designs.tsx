// The declarations' design union: each design takes its own design settings and refuses
// another design's, and an alias tag takes its design's.
import { KpiTile, KeyMessage, ProcessSteps, ChevronSteps } from "@typeslides/library";
import { Slide } from "@typeslides/components";

export const ok = (
  <Slide layout="title-only">
    <KpiTile label="Revenue" value="$41M" delta="+18%" upColor="#1B5E20" />
    <KpiTile design="headline" label="Revenue" value="$41M" />
    <KeyMessage design="subtle">The one thing to remember.</KeyMessage>
    <ProcessSteps design="chevron" items={["Plan", "Build"]} stepHeight="2cm" />
    <ChevronSteps items={["Plan", "Build"]} stepHeight="2cm" />
  </Slide>
);

export const refused = (
  <Slide layout="title-only">
    {/* @ts-expect-error: upColor is a design setting of basic, not of headline */}
    <KpiTile design="headline" label="Revenue" value="$41M" upColor="#1B5E20" />
    {/* @ts-expect-error: ProcessSteps has no design ring */}
    <ProcessSteps design="ring" items={["Plan"]} stepHeight="2cm" />
    {/* @ts-expect-error: an alias tag takes no design */}
    <ChevronSteps design="chevron" items={["Plan"]} stepHeight="2cm" />
  </Slide>
);
