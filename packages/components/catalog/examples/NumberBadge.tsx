// NumberBadge: numbers beside the steps they mark.
import { Box, Slide, TextBox, Title } from "@typeslides/components";
import { NumberBadge } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>NumberBadge</Title>
      <Box key="steps" position="absolute" inset="5cm auto auto 2cm" width="20cm" flexDirection="column" gap="0.5cm">
        <Box key="one" flexDirection="row" gap="0.5cm" alignItems="center">
          <NumberBadge key="badge1" design="circle" number={1} />
          <TextBox key="text1" flexGrow={1}>Collect the data</TextBox>
        </Box>
        <Box key="two" flexDirection="row" gap="0.5cm" alignItems="center">
          <NumberBadge key="badge2" design="circle" number={2} />
          <TextBox key="text2" flexGrow={1}>Check it with the owners</TextBox>
        </Box>
      </Box>
    </Slide>
  );
}
