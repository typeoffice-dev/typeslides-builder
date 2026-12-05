// The part's name in the section header's title, what it covers in its body.
import { Placeholder, Title } from "@typeslides/components";
import type { SectionBreakContract } from "@typeslides/library";

export default function Heading({ title, subtitle }: SectionBreakContract) {
  return (
    <>
      <Title>{title}</Title>
      {subtitle === undefined ? null : (
        <Placeholder type="body" idx={1}>
          {subtitle}
        </Placeholder>
      )}
    </>
  );
}
