// KpiTile: a row of figures, each with its label and change.
import { Box, KpiTile, Slide, Title } from "@typeslides/components";

export default function Example() {
  return (
    <Slide layout="obj" key="example">
      <Title>KpiTile</Title>
      <Box key="figures" position="absolute" inset="5cm auto auto 2cm" width="29cm" flexDirection="row" gap="1cm">
        <KpiTile key="revenue" flexGrow={1} label="Revenue" value="$12.5M" delta="+12%" />
        <KpiTile key="margin" flexGrow={1} label="Margin" value="31%" delta="+2pt" />
        <KpiTile key="churn" flexGrow={1} label="Churn" value="3.1%" delta="-0.4pt" />
      </Box>
    </Slide>
  );
}
