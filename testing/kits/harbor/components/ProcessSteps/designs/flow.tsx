// The steps as rounded boxes of equal width in one row, each in the step fill.
import { Box, P, R, Shape } from "@typeslides/components";
import type { LayoutItemProps } from "@typeslides/components";
import type { ProcessStepsContract } from "@typeslides/library";

export default function Flow({
  items,
  stepHeight = "1.5cm",
  fill = { scheme: "accent1" },
  color = { scheme: "bg1" },
  textSize = "14pt",
  ...place
}: ProcessStepsContract & LayoutItemProps) {
  return (
    <Box {...place} flexDirection="row" gap="0.3cm">
      {items.map((item, i) => (
        <Shape key={`step${i}`} geometry="roundRect" fill={fill} line="none" flexGrow={1} flexBasis="0cm" height={stepHeight}>
          <P align="ctr">
            <R color={color} size={textSize}>
              {item}
            </R>
          </P>
        </Shape>
      ))}
    </Box>
  );
}
