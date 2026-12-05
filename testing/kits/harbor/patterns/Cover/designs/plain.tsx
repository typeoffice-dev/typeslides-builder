// The deck's title on the harbor title layout, what it is about under it.
import { CenteredTitle, Subtitle } from "@typeslides/components";
import type { CoverContract } from "@typeslides/library";

export default function Plain({ title, subtitle }: CoverContract) {
  return (
    <>
      <CenteredTitle>{title}</CenteredTitle>
      {subtitle ? <Subtitle>{subtitle}</Subtitle> : null}
    </>
  );
}
