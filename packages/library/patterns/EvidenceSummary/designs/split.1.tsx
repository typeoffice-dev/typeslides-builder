// The conclusion in a band at the left third, the evidence across the rest of the body.
import { Box, Title } from "@typeslides/components";
import type { TypeSlidesElements } from "@typeslides/components";
import { KeyMessage } from "@typeslides/library";
import type { EvidenceSummaryContract } from "@typeslides/library";

export default function Split({ title, summary, children }: EvidenceSummaryContract & { children?: TypeSlidesElements }) {
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} display="grid" gridTemplateColumns="3fr 7fr" gap="1cm">
        <KeyMessage design="band">{summary}</KeyMessage>
        {children}
      </Box>
    </>
  );
}
