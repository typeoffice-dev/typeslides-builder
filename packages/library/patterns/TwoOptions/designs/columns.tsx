// The two choices as the items of the layout's two bodies, side by side.
import { Placeholder, Title } from "@typeslides/components";
import type { TwoOptionsContract } from "@typeslides/library";

export default function Columns({ title, left, right }: TwoOptionsContract) {
  return (
    <>
      <Title>{title}</Title>
      <Placeholder type="body" idx={1} items={left} />
      <Placeholder type="body" idx={2} items={right} />
    </>
  );
}
