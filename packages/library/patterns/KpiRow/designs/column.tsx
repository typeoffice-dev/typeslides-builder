// The figures as tiles of equal height stacked in a column down the body.
import { Box, Title } from "@typeslides/components";
import type { Length } from "@typeslides/components";
import { KpiTile } from "@typeslides/library";
import type { KpiRowContract } from "@typeslides/library";

export default function Column({ title, metrics, spacing = "0.5cm" }: KpiRowContract & { spacing?: Length }) {
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} flexDirection="column" gap={spacing}>
        {metrics.map((m) => (
          <KpiTile flexGrow={1} flexBasis="0cm" minHeight="0cm" label={m.label} value={m.value} delta={m.delta} valueSize="28pt" />
        ))}
      </Box>
    </>
  );
}
