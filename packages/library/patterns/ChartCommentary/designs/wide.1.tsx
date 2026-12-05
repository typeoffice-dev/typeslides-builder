// The chart across two thirds of the body, the points it supports beside it.
import { Box, BulletList, Title } from "@typeslides/components";
import type { TypeSlidesElements } from "@typeslides/components";
import type { ChartCommentaryContract } from "@typeslides/library";

export default function Wide({ title, points, children }: ChartCommentaryContract & { children?: TypeSlidesElements }) {
  return (
    <>
      <Title>{title}</Title>
      <Box area={{ placeholder: { type: "body", idx: 1 } }} display="grid" gridTemplateColumns="2fr 1fr" gap="1cm">
        {children}
        <BulletList items={points} />
      </Box>
    </>
  );
}
