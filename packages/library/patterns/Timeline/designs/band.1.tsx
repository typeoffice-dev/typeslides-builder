// The steps as boxes of equal width along one band across the body.
import { Box, P, R, TextBox, Title } from "@typeslides/components";
import type { TimelineContract } from "@typeslides/library";

export default function Band({ title, steps }: TimelineContract) {
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} flexDirection="row" alignItems="flex-start" gap="0.5cm">
        {steps.map((step) => (
          <TextBox flexGrow={1} flexBasis="0cm" minWidth="0cm" fill={{ scheme: "lt2" }}>
            <P>
              <R bold>{step.date}</R>
            </P>
            <P>{step.title}</P>
            {step.description === undefined ? null : <P>{step.description}</P>}
          </TextBox>
        ))}
      </Box>
    </>
  );
}
