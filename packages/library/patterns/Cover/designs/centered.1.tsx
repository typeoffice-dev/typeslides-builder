// The deck's title centred on a title slide, what it is about under it.
import { CenteredTitle, Subtitle } from "@typeslides/components";
import type { CoverContract } from "@typeslides/library";

export default function Centered({ title, subtitle }: CoverContract) {
  return (
    <>
      <CenteredTitle>{title}</CenteredTitle>
      {subtitle === undefined ? null : <Subtitle>{subtitle}</Subtitle>}
    </>
  );
}
