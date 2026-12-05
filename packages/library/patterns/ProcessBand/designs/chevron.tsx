// The steps as chevrons set into each other across the middle of the body.
import { Box, Title } from "@typeslides/components";
import { ProcessSteps } from "@typeslides/library";
import type { ProcessBandContract } from "@typeslides/library";

export default function Chevron({ title, steps }: ProcessBandContract) {
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} flexDirection="column" justifyContent="center">
        <ProcessSteps design="chevron" stepHeight="2.5cm" items={steps} />
      </Box>
    </>
  );
}
