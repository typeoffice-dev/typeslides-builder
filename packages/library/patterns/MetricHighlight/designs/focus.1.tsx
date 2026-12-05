// The figure large in the body, what it means in a band under it.
import { Box, Title } from "@typeslides/components";
import { KeyMessage, KpiTile } from "@typeslides/library";
import type { MetricHighlightContract } from "@typeslides/library";

export default function Focus({ title, metric, meaning }: MetricHighlightContract) {
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} flexDirection="column" gap="1cm" justifyContent="center">
        {metric.map((m) => (
          <KpiTile label={m.label} value={m.value} delta={m.delta} valueSize="72pt" />
        ))}
        <KeyMessage design="band" height="2cm">
          {meaning}
        </KeyMessage>
      </Box>
    </>
  );
}
