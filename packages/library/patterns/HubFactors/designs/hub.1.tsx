// The subject at the centre of the body, what drives it around it.
import { Box, Title } from "@typeslides/components";
import { HubSpoke } from "@typeslides/library";
import type { HubFactorsContract } from "@typeslides/library";

export default function Hub({ title, center, factors }: HubFactorsContract) {
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} alignItems="center" justifyContent="center">
        <HubSpoke key="factors" radius="4.5cm" center={center} items={factors} />
      </Box>
    </>
  );
}
