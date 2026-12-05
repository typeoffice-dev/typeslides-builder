// Box: two text boxes side by side, sized by the row they share.
import { Box, Slide, TextBox, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Box</Title>
      <Box key="row" position="absolute" inset="4.5cm auto auto 1.27cm" width="31cm" flexDirection="row" gap="1cm">
        <TextBox key="left" flexGrow={1}>The left column takes half the row.</TextBox>
        <TextBox key="right" flexGrow={1}>The right column takes the other half.</TextBox>
      </Box>
    </Slide>
  );
}
