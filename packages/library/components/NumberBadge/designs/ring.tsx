// The number in a ring: the circle drawn as a band of the fill around an open middle, so the
// number takes the slide's text color unless the call gives one.
import { P, R, Shape } from "@typeslides/components";
import type { NumberBadgeContract } from "@typeslides/library";

export default function Ring({
  number,
  size = "0.5in",
  fill = { scheme: "accent1" },
  color = { scheme: "tx1" },
  textSize = "16pt",
  frame,
  name,
}: NumberBadgeContract) {
  return (
    <Shape
      geometry={{ preset: "donut", adjust: { adj: 12000 } }}
      fill={fill}
      line="none"
      frame={frame}
      width={frame ? undefined : size}
      height={frame ? undefined : size}
      name={name}
    >
      <P align="ctr">
        <R bold color={color} size={textSize}>
          {number}
        </R>
      </P>
    </Shape>
  );
}
