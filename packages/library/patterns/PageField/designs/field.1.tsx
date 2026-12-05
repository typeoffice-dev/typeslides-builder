// The whole slide one field of the first accent, the message centred on it.
import { Box, R, Shape, TextBox } from "@typeslides/components";
import type { PageFieldContract } from "@typeslides/library";

export default function Field({ message }: PageFieldContract) {
  return (
    <Box position="absolute" inset="0" display="grid" alignItems="center" justifyItems="center">
      <Shape
        gridRow="1"
        gridColumn="1"
        alignSelf="stretch"
        justifySelf="stretch"
        geometry="rect"
        fill={{ scheme: "accent1" }}
        line="none"
        decorative
      />
      <TextBox gridRow="1" gridColumn="1" width="80%">
        <R color={{ scheme: "bg1" }}>{message}</R>
      </TextBox>
    </Box>
  );
}
