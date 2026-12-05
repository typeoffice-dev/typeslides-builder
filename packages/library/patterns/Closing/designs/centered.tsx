// The last word centred on a title slide, where to follow up under it.
import { CenteredTitle, Subtitle } from "@typeslides/components";
import type { ClosingContract } from "@typeslides/library";

export default function Centered({ title, subtitle }: ClosingContract) {
  return (
    <>
      <CenteredTitle>{title}</CenteredTitle>
      {subtitle === undefined ? null : <Subtitle>{subtitle}</Subtitle>}
    </>
  );
}
