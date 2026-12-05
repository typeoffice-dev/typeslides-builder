// The figures as tiles of equal width in a row across the body.
import { Box, Title } from "@typeslides/components";
import { KpiTile } from "@typeslides/library";
import type { KpiRowContract } from "@typeslides/library";

export default function Tiles({ title, metrics }: KpiRowContract) {
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} flexDirection="row" alignItems="flex-start" gap="1cm">
        {metrics.map((m) => (
          <KpiTile flexGrow={1} flexBasis="0cm" minWidth="0cm" label={m.label} value={m.value} delta={m.delta} />
        ))}
      </Box>
    </>
  );
}
