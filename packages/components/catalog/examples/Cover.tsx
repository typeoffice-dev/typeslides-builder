// Cover: the deck's title and what it is about.
import { Slide } from "@typeslides/components";
import { Cover } from "@typeslides/library";

export default function Example() {
  return (
    <Slide layout="title" key="cover">
      <Cover design="centered" title="Quarterly business review" subtitle="Third quarter, 2026" />
    </Slide>
  );
}
