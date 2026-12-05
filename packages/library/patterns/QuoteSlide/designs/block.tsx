// The words large in a quote block across the middle of the body, who said them under it.
import { Box } from "@typeslides/components";
import { Quote } from "@typeslides/library";
import type { QuoteSlideContract } from "@typeslides/library";

export default function Block({ quote, source }: QuoteSlideContract) {
  return (
    <Box area={{ placeholder: { type: "body", idx: 1 } }} flexDirection="column" justifyContent="center">
      <Quote design="block" size="32pt" source={source}>
        {quote}
      </Quote>
    </Box>
  );
}
