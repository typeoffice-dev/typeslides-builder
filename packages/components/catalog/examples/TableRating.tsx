// TableRating: each criterion rated for each option.
import { Slide } from "@typeslides/components";
import { TableRating } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="table-rating">
      <TableRating design="grid" title="How the options rate" table={[["Criterion", "Build", "Buy"], ["Cost over three years", "●●○", "●○○"], ["Time to launch", "●○○", "●●●"], ["Fit to our process", "●●●", "●●○"]]} columns={["13.33cm", "9cm", "9cm"]} />
    </Slide>
  );
}
