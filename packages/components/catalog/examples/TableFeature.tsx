// TableFeature: which plan has which feature, marked.
import { Slide } from "@typeslides/components";
import { TableFeature } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="titleOnly" key="table-feature">
      <TableFeature design="grid" title="Plans and their features" table={[["Feature", "Basic", "Team", "Enterprise"], ["Shared decks", "✔", "✔", "✔"], ["Version history", "–", "✔", "✔"], ["Single sign-on", "–", "–", "✔"]]} columns={["13.33cm", "6cm", "6cm", "6cm"]} />
    </Slide>
  );
}
