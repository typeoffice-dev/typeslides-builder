// Swatch: a palette, each color with its name and value.
import { Box, Slide, Swatch, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>Swatch</Title>
      <Box key="palette" position="absolute" inset="5cm auto auto 2cm" width="20cm" flexDirection="row" gap="0.5cm">
        <Swatch key="navy" width="4cm" color="#2E75B6" label="Blue" />
        <Swatch key="orange" width="4cm" color="#C55A11" label="Rust" />
        <Swatch key="accent" width="4cm" color={{ scheme: "accent6" }} label="Accent 6" value="theme" />
      </Box>
    </Slide>
  );
}
