// The figure large over its label on a band of the second accent, without the change.
import { P, R, Shape } from "@typeslides/components";
import type { Frame, LayoutItemProps } from "@typeslides/components";
import type { KpiTileContract } from "@typeslides/library";

export default function Figure({
  label,
  value,
  valueSize = "32pt",
  frame,
  name,
  position,
  inset,
  width,
  height,
}: KpiTileContract & LayoutItemProps & { frame?: Frame; name?: string }) {
  return (
    <Shape
      geometry="rect"
      fill={{ scheme: "accent2" }}
      line="none"
      frame={frame}
      name={name}
      position={position}
      inset={inset}
      width={width}
      height={height}
    >
      <P align="ctr">
        <R bold size={valueSize} color={{ scheme: "bg1" }}>
          {value}
        </R>
      </P>
      <P align="ctr">
        <R color={{ scheme: "bg1" }}>{label}</R>
      </P>
    </Shape>
  );
}
